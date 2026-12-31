//! Local backup and restore. Only application-owned cache files and a SQLite
//! snapshot are copied. Restore always creates a separate data directory.
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use rusqlite::{Connection, OpenFlags, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::{Repository, blake3_file, verify_catalog_snapshot};
use crate::error::{AppError, AppResult};
use crate::export_file_safety::{GrantedParent, ProtectedRoot};
use crate::paths::AppPaths;
use crate::source_identity::{identity_key, paths_overlap};

const DATABASE: &str = "photo-organizer.sqlite3";
const MANIFEST: &str = "backup-manifest.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalMaintenancePlan {
    pub kind: MaintenanceKind,
    pub source_path: String,
    pub destination_path: String,
    pub file_count: u64,
    pub estimated_bytes: u64,
    pub authorization_token: String,
}

#[derive(Clone, PartialEq, Eq)]
struct DirectoryBinding {
    root: ProtectedRoot,
    unix_identity: Option<(u64, u64)>,
}

fn bind_directory(path: &Path) -> AppResult<DirectoryBinding> {
    let path = real_directory(path)?;
    #[cfg(unix)]
    let unix_identity = {
        use std::os::unix::fs::MetadataExt;
        let metadata = fs::metadata(&path)?;
        Some((metadata.dev(), metadata.ino()))
    };
    #[cfg(not(unix))]
    let unix_identity = None;
    Ok(DirectoryBinding {
        root: ProtectedRoot::from_existing(&path)?,
        unix_identity,
    })
}

struct PendingPlan {
    created: Instant,
    plan: LocalMaintenancePlan,
    source: DirectoryBinding,
    parent: DirectoryBinding,
    manifest_hash: Option<String>,
    catalog_id: String,
}

fn pending_plans() -> &'static parking_lot::Mutex<std::collections::HashMap<String, PendingPlan>> {
    static PLANS: OnceLock<parking_lot::Mutex<std::collections::HashMap<String, PendingPlan>>> =
        OnceLock::new();
    PLANS.get_or_init(Default::default)
}

fn authorize(
    mut plan: LocalMaintenancePlan,
    repository: &Repository,
) -> AppResult<LocalMaintenancePlan> {
    let source = bind_directory(Path::new(&plan.source_path))?;
    let parent = bind_directory(
        Path::new(&plan.destination_path)
            .parent()
            .ok_or_else(|| invalid("destination has no parent"))?,
    )?;
    let manifest_hash = if plan.kind == MaintenanceKind::Restore {
        Some(hash_regular(&Path::new(&plan.source_path).join(MANIFEST))?)
    } else {
        None
    };
    let catalog_id = repository.catalog_id()?;
    let mut plans = pending_plans().lock();
    plans.retain(|_, pending| pending.created.elapsed() < Duration::from_secs(15 * 60));
    if plans.len() >= 64
        && let Some(key) = plans.keys().next().cloned()
    {
        plans.remove(&key);
    }
    plan.authorization_token = Uuid::new_v4().to_string();
    plans.insert(
        plan.authorization_token.clone(),
        PendingPlan {
            created: Instant::now(),
            plan: plan.clone(),
            source,
            parent,
            manifest_hash,
            catalog_id,
        },
    );
    Ok(plan)
}

fn consume_authorization(plan: &LocalMaintenancePlan, repository: &Repository) -> AppResult<()> {
    let saved = pending_plans().lock().remove(&plan.authorization_token);
    match saved {
        Some(pending)
            if pending.created.elapsed() < Duration::from_secs(15 * 60)
                && pending.plan == *plan =>
        {
            if repository.catalog_id()? != pending.catalog_id {
                return Err(invalid("active catalog changed after preview"));
            }
            let source = bind_directory(Path::new(&plan.source_path))?;
            let parent = bind_directory(
                Path::new(&plan.destination_path)
                    .parent()
                    .ok_or_else(|| invalid("destination has no parent"))?,
            )?;
            if source != pending.source || parent != pending.parent {
                return Err(invalid("maintenance directory changed after preview"));
            }
            if let Some(expected_hash) = pending.manifest_hash
                && hash_regular(&Path::new(&plan.source_path).join(MANIFEST))? != expected_hash
            {
                return Err(invalid("backup manifest changed after preview"));
            }
            Ok(())
        }
        _ => Err(invalid(
            "maintenance preview expired, changed, or was not authorized",
        )),
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MaintenanceKind {
    Backup,
    Restore,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BackupManifest {
    version: u32,
    schema_version: i64,
    catalog_id: String,
    database_blake3: String,
    files: Vec<CacheEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CacheEntry {
    directory: String,
    name: String,
    size: u64,
    blake3: String,
}

fn invalid(message: impl Into<String>) -> AppError {
    AppError::InvalidArgument(message.into())
}

fn is_reparse(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn real_directory(path: &Path) -> AppResult<PathBuf> {
    if !path.is_absolute()
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return Err(invalid(
            "directory must be an absolute path without parent segments",
        ));
    }
    for ancestor in path.ancestors() {
        let metadata = fs::symlink_metadata(ancestor)?;
        if !metadata.is_dir() || is_reparse(&metadata) {
            return Err(invalid(
                "symbolic links and reparse directories are not allowed",
            ));
        }
    }
    Ok(fs::canonicalize(path)?)
}

fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.contains("..")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        && name.to_ascii_lowercase().ends_with(".jpg")
}

fn open_regular(path: &Path) -> AppResult<File> {
    let parent = path.parent().ok_or_else(|| invalid("file has no parent"))?;
    real_directory(parent)?;
    let _parent_lease = GrantedParent::grant_existing(parent, &[])?;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let file = options.open(path)?;
    let metadata = file.metadata()?;
    let link_metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || is_reparse(&metadata) || is_reparse(&link_metadata) {
        return Err(invalid("only regular, non-linked files are allowed"));
    }
    Ok(file)
}

fn write_new(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let parent = path.parent().ok_or_else(|| invalid("file has no parent"))?;
    real_directory(parent)?;
    let _parent_lease = GrantedParent::grant_existing(parent, &[])?;
    let mut output = OpenOptions::new().write(true).create_new(true).open(path)?;
    output.write_all(bytes)?;
    output.sync_all()?;
    Ok(())
}

fn copy_new(source: &Path, target: &Path) -> AppResult<()> {
    let parent = target
        .parent()
        .ok_or_else(|| invalid("file has no parent"))?;
    real_directory(parent)?;
    let _parent_lease = GrantedParent::grant_existing(parent, &[])?;
    let mut input = open_regular(source)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)?;
    std::io::copy(&mut input, &mut output)?;
    output.sync_all()?;
    Ok(())
}

fn hash_regular(path: &Path) -> AppResult<String> {
    let mut file = open_regular(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

fn cache_files(root: &Path) -> AppResult<Vec<(String, String, u64)>> {
    let mut files = Vec::new();
    for directory in ["thumbnails", "previews"] {
        let path = root.join(directory);
        if !path.try_exists()? {
            continue;
        }
        real_directory(&path)?;
        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            let metadata = fs::symlink_metadata(entry.path())?;
            if is_reparse(&metadata) || !metadata.is_file() {
                return Err(invalid("cache contains a linked or non-file entry"));
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if safe_name(&name) {
                files.push((directory.into(), name, metadata.len()));
            }
        }
    }
    files.sort();
    Ok(files)
}

fn protect_destination(
    repository: &Repository,
    paths: &AppPaths,
    destination: &Path,
    extra: &[PathBuf],
) -> AppResult<()> {
    let key = identity_key(destination);
    let mut protected = repository
        .library_source_roots()?
        .into_iter()
        .map(|root| root.source_path)
        .collect::<Vec<_>>();
    protected.push(paths.data_dir.clone());
    protected.extend_from_slice(extra);
    for root in protected {
        let root = fs::canonicalize(&root).unwrap_or(root);
        if paths_overlap(&key, &identity_key(&root)) {
            return Err(AppError::UnsafePath(destination.to_path_buf()));
        }
    }
    Ok(())
}

fn destination_name(kind: MaintenanceKind, id: Uuid) -> String {
    let label = match kind {
        MaintenanceKind::Backup => "backup",
        MaintenanceKind::Restore => "restore",
    };
    format!("photo-organizer-{label}-{id}")
}

fn validate_destination(
    repository: &Repository,
    paths: &AppPaths,
    plan: &LocalMaintenancePlan,
    extra: &[PathBuf],
) -> AppResult<PathBuf> {
    let destination = Path::new(&plan.destination_path);
    let parent = real_directory(
        destination
            .parent()
            .ok_or_else(|| invalid("destination has no parent"))?,
    )?;
    let name = destination
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| invalid("invalid destination name"))?;
    let prefix = match plan.kind {
        MaintenanceKind::Backup => "photo-organizer-backup-",
        MaintenanceKind::Restore => "photo-organizer-restore-",
    };
    let id = name
        .strip_prefix(prefix)
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or_else(|| invalid("invalid destination name"))?;
    if name != destination_name(plan.kind, id) {
        return Err(invalid("invalid destination name"));
    }
    let destination = parent.join(name);
    if destination.try_exists()? || fs::symlink_metadata(&destination).is_ok() {
        return Err(invalid("destination already exists"));
    }
    protect_destination(repository, paths, &destination, extra)?;
    Ok(destination)
}

fn make_plan(
    kind: MaintenanceKind,
    source: &Path,
    parent: &Path,
    files: u64,
    bytes: u64,
) -> AppResult<LocalMaintenancePlan> {
    let parent = real_directory(parent)?;
    Ok(LocalMaintenancePlan {
        kind,
        source_path: source.to_string_lossy().into_owned(),
        destination_path: parent
            .join(destination_name(kind, Uuid::new_v4()))
            .to_string_lossy()
            .into_owned(),
        file_count: files,
        estimated_bytes: bytes,
        authorization_token: String::new(),
    })
}

pub fn preview_backup(
    repository: &Repository,
    paths: &AppPaths,
    parent: &Path,
) -> AppResult<LocalMaintenancePlan> {
    let source = real_directory(&paths.data_dir)?;
    let files = cache_files(&source)?;
    let bytes = fs::metadata(&paths.database_path)?
        .len()
        .saturating_add(files.iter().map(|entry| entry.2).sum::<u64>());
    let plan = make_plan(
        MaintenanceKind::Backup,
        &source,
        parent,
        files.len() as u64 + 2,
        bytes,
    )?;
    validate_destination(repository, paths, &plan, &[])?;
    authorize(plan, repository)
}

fn read_manifest(source: &Path) -> AppResult<BackupManifest> {
    real_directory(source)?;
    let mut bytes = Vec::new();
    open_regular(&source.join(MANIFEST))?
        .take(32 * 1024 * 1024)
        .read_to_end(&mut bytes)?;
    let manifest: BackupManifest = serde_json::from_slice(&bytes)?;
    if manifest.version != 1
        || manifest.schema_version != 19
        || Uuid::parse_str(&manifest.catalog_id).is_err()
    {
        return Err(invalid("unsupported backup manifest"));
    }
    let mut seen = HashSet::new();
    for entry in &manifest.files {
        if !matches!(entry.directory.as_str(), "thumbnails" | "previews")
            || !safe_name(&entry.name)
            || !seen.insert((entry.directory.clone(), entry.name.clone()))
        {
            return Err(invalid("invalid or duplicate cache entry"));
        }
    }
    for suffix in ["-wal", "-shm", "-journal"] {
        if source.join(format!("{DATABASE}{suffix}")).exists() {
            return Err(invalid("backup has unexpected SQLite sidecar files"));
        }
    }
    let db = source.join(DATABASE);
    drop(open_regular(&db)?);
    if hash_regular(&db)? != manifest.database_blake3 {
        return Err(invalid("backup database checksum mismatch"));
    }
    verify_catalog_snapshot(&db, manifest.schema_version)?;
    let connection = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    connection.execute_batch("PRAGMA trusted_schema=OFF;")?;
    let catalog_id: String = connection.query_row(
        "SELECT catalog_id FROM catalog_runtime_state WHERE singleton=1",
        [],
        |row| row.get(0),
    )?;
    if catalog_id != manifest.catalog_id {
        return Err(invalid("backup catalog identity mismatch"));
    }
    for entry in &manifest.files {
        let file = source.join(&entry.directory).join(&entry.name);
        if open_regular(&file)?.metadata()?.len() != entry.size
            || hash_regular(&file)? != entry.blake3
        {
            return Err(invalid("backup cache checksum mismatch"));
        }
    }
    Ok(manifest)
}

fn backup_source_roots(source: &Path) -> AppResult<Vec<PathBuf>> {
    let db = source.join(DATABASE);
    let connection = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    connection.execute_batch("PRAGMA trusted_schema=OFF;")?;
    let mut statement = connection.prepare("SELECT source_path FROM libraries")?;
    let rows = statement.query_map([], |row| row.get::<_, String>(0).map(PathBuf::from))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn preview_restore(
    repository: &Repository,
    paths: &AppPaths,
    source: &Path,
    parent: &Path,
) -> AppResult<LocalMaintenancePlan> {
    let source = real_directory(source)?;
    let manifest = read_manifest(&source)?;
    let bytes = fs::metadata(source.join(DATABASE))?
        .len()
        .saturating_add(manifest.files.iter().map(|entry| entry.size).sum::<u64>());
    let plan = make_plan(
        MaintenanceKind::Restore,
        &source,
        parent,
        manifest.files.len() as u64 + 2,
        bytes,
    )?;
    let mut roots = backup_source_roots(&source)?;
    roots.push(source);
    validate_destination(repository, paths, &plan, &roots)?;
    authorize(plan, repository)
}

fn audit(
    paths: &AppPaths,
    plan: &LocalMaintenancePlan,
    state: &str,
    error: Option<&str>,
) -> AppResult<()> {
    let directory = real_directory(&paths.log_dir)?;
    let path = directory.join(format!("maintenance-{}-{state}.json", Uuid::new_v4()));
    let line = serde_json::to_string(&serde_json::json!({
        "time": chrono::Utc::now().to_rfc3339(), "state": state, "plan": plan, "error": error
    }))?;
    write_new(&path, line.as_bytes())
}

fn create_backup(repository: &Repository, paths: &AppPaths, destination: &Path) -> AppResult<()> {
    let files = cache_files(&paths.data_dir)?;
    let version = repository.snapshot_catalog_to(&destination.join(DATABASE))?;
    let mut entries = Vec::new();
    for (directory, name, _) in files {
        let target_dir = destination.join(&directory);
        if !target_dir.exists() {
            fs::create_dir(&target_dir)?;
        }
        let target = target_dir.join(&name);
        copy_new(&paths.data_dir.join(&directory).join(&name), &target)?;
        entries.push(CacheEntry {
            directory,
            name,
            size: fs::metadata(&target)?.len(),
            blake3: blake3_file(&target)?,
        });
    }
    // Cache files can disappear during a scan. Mark unavailable references for
    // regeneration on the next scan instead of exporting a broken ready entry.
    let database = destination.join(DATABASE);
    let available = entries
        .iter()
        .filter(|entry| entry.directory == "thumbnails")
        .map(|entry| entry.name.as_str())
        .collect::<HashSet<_>>();
    let thumbnail_root = real_directory(&paths.thumbnail_dir)?;
    let mut connection = Connection::open_with_flags(&database, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    connection.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA journal_mode=DELETE;")?;
    let transaction = connection.transaction()?;
    let references = {
        let mut statement = transaction.prepare("SELECT id, cache_path FROM thumbnails")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    for (id, path) in references {
        let path = Path::new(&path);
        let in_cache = path
            .parent()
            .is_some_and(|parent| identity_key(parent) == identity_key(&thumbnail_root));
        let present = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| available.contains(name));
        if !in_cache || !present {
            transaction.execute(
                "UPDATE thumbnails SET status='missing', cache_path=?1 WHERE id=?2",
                params![
                    thumbnail_root
                        .join(format!("missing-{id}.jpg"))
                        .to_string_lossy(),
                    id
                ],
            )?;
        }
    }
    transaction.commit()?;
    drop(connection);
    verify_catalog_snapshot(&database, version)?;
    let manifest = BackupManifest {
        version: 1,
        schema_version: version,
        catalog_id: repository.catalog_id()?,
        database_blake3: blake3_file(&destination.join(DATABASE))?,
        files: entries,
    };
    write_new(
        &destination.join(MANIFEST),
        &serde_json::to_vec_pretty(&manifest)?,
    )?;
    read_manifest(destination)?;
    Ok(())
}

fn restore_backup(source: &Path, destination: &Path) -> AppResult<()> {
    let manifest = read_manifest(source)?;
    copy_new(&source.join(DATABASE), &destination.join(DATABASE))?;
    for entry in &manifest.files {
        let target_dir = destination.join(&entry.directory);
        if !target_dir.exists() {
            fs::create_dir(&target_dir)?;
        }
        let target = target_dir.join(&entry.name);
        copy_new(&source.join(&entry.directory).join(&entry.name), &target)?;
        if blake3_file(&target)? != entry.blake3 {
            return Err(invalid("restored cache checksum mismatch"));
        }
    }
    for directory in ["thumbnails", "previews"] {
        let path = destination.join(directory);
        if !path.exists() {
            fs::create_dir(path)?;
        }
    }
    let db_path = destination.join(DATABASE);
    if blake3_file(&db_path)? != manifest.database_blake3 {
        return Err(invalid("restored database checksum mismatch"));
    }
    let mut connection = Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    connection.execute_batch(
        "PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON; PRAGMA journal_mode=DELETE;",
    )?;
    let transaction = connection.transaction()?;
    let thumb_names = manifest
        .files
        .iter()
        .filter(|entry| entry.directory == "thumbnails")
        .map(|entry| entry.name.as_str())
        .collect::<HashSet<_>>();
    let thumbnails = {
        let mut statement = transaction.prepare("SELECT id, cache_path, status FROM thumbnails")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    for (id, old_path, status) in thumbnails {
        let name = Path::new(&old_path)
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| safe_name(name))
            .ok_or_else(|| invalid("invalid thumbnail reference in backup"))?;
        let present = thumb_names.contains(name);
        let path = destination.join("thumbnails").join(if present {
            name.to_owned()
        } else {
            format!("missing-{id}.jpg")
        });
        transaction.execute(
            "UPDATE thumbnails SET cache_path=?1, status=?2 WHERE id=?3",
            params![
                path.to_string_lossy(),
                if present { status.as_str() } else { "missing" },
                id
            ],
        )?;
    }
    // Keep historical records while preventing automatic replay in the restored catalog.
    transaction.execute("UPDATE analysis_jobs SET status='cancelled', error_message='Cancelled during catalog restore' WHERE status IN ('queued','running','paused','cancelling','interrupted')", [])?;
    transaction.execute("UPDATE analysis_job_items SET status='skipped', error_message='Cancelled during catalog restore' WHERE status IN ('queued','running')", [])?;
    transaction.execute("UPDATE assets SET semantic_status='not_analyzed' WHERE semantic_status IN ('queued','running')", [])?;
    transaction.execute("UPDATE copy_export_jobs SET state='interrupted', cancel_requested=0 WHERE state IN ('queued','running','cancelling','rolling_back')", [])?;
    transaction.execute(
        "UPDATE organization_plans_v2 SET status='stale' WHERE status='ready'",
        [],
    )?;
    // Keep export history visible while preventing restored plans from
    // operating on files owned by the original catalog.
    transaction.execute(
        "INSERT OR REPLACE INTO workflow_preferences(key,value_json,updated_at)
         SELECT 'restored_readonly_export_plans', json_group_array(id), strftime('%Y-%m-%dT%H:%M:%fZ','now')
         FROM organization_plans_v2",
        [],
    )?;
    transaction.execute(
        "UPDATE catalog_runtime_state SET catalog_id=?1, instance_epoch=0 WHERE singleton=1",
        [Uuid::new_v4().to_string()],
    )?;
    transaction.commit()?;
    drop(connection);
    verify_catalog_snapshot(&db_path, manifest.schema_version)?;
    write_new(
        &destination.join("restore-info.json"),
        &serde_json::to_vec_pretty(&serde_json::json!({
            "version": 1, "sourceCatalogId": manifest.catalog_id, "restoredAt": chrono::Utc::now().to_rfc3339()
        }))?,
    )?;
    Ok(())
}

pub fn execute(
    repository: &Repository,
    paths: &AppPaths,
    plan: &LocalMaintenancePlan,
) -> AppResult<()> {
    consume_authorization(plan, repository)?;
    let source = real_directory(Path::new(&plan.source_path))?;
    let extra = match plan.kind {
        MaintenanceKind::Backup => {
            if identity_key(&source) != identity_key(&real_directory(&paths.data_dir)?) {
                return Err(invalid(
                    "backup source must be the application data directory",
                ));
            }
            Vec::new()
        }
        MaintenanceKind::Restore => {
            read_manifest(&source)?;
            let mut roots = backup_source_roots(&source)?;
            roots.push(source.clone());
            roots
        }
    };
    let destination = validate_destination(repository, paths, plan, &extra)?;
    audit(paths, plan, "prepared", None)?;
    let result = (|| {
        let parent = destination
            .parent()
            .ok_or_else(|| invalid("destination has no parent"))?;
        let _parent_lease = GrantedParent::grant_existing(parent, &[])?;
        fs::create_dir(&destination)?; // exclusive creation, never reuse an existing directory
        real_directory(&destination)?;
        let _destination_lease = GrantedParent::grant_existing(&destination, &[])?;
        match plan.kind {
            MaintenanceKind::Backup => create_backup(repository, paths, &destination),
            MaintenanceKind::Restore => restore_backup(&source, &destination),
        }
    })();
    match &result {
        Ok(()) => audit(paths, plan, "completed", None)?,
        Err(error) => {
            let _ = audit(paths, plan, "failed", Some(&error.to_string()));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_restore_creates_independent_verified_catalog_without_touching_sources() {
        let temp = tempfile::tempdir().expect("temporary fixture");
        let data = temp.path().join("data");
        let originals = temp.path().join("originals");
        let outputs = temp.path().join("输出 Кириллица 空格 🖼");
        fs::create_dir(&originals).expect("original fixture directory");
        fs::create_dir(&outputs).expect("output fixture directory");
        let original = originals.join("photo.jpg");
        fs::write(&original, b"original fixture").expect("original fixture");
        let paths = AppPaths::initialize(&data).expect("app paths");
        let repository = Repository::new(&paths.database_path);
        repository.initialize().expect("initialize");
        let (library, _) = repository
            .begin_scan(originals.to_str().unwrap(), "fixture-scan")
            .expect("source");
        let thumb = paths.thumbnail_dir.join("fixture-grid-640-v1.jpg");
        fs::write(&thumb, b"thumbnail fixture").expect("thumbnail");
        let connection = Connection::open(&paths.database_path).expect("catalog");
        connection.execute(
            "INSERT INTO assets(library_id,asset_identity_key,absolute_path,relative_path,file_name,extension,file_size,modified_at,fingerprint,file_status,scan_status,analysis_status,semantic_status,first_seen_at,last_seen_at)
             VALUES(?1,'fixture',?2,'photo.jpg','photo.jpg','jpg',10,1,'fingerprint','present','indexed','completed','queued','now','now')",
            params![library, original.to_string_lossy()],
        ).expect("asset");
        let asset = connection.last_insert_rowid();
        connection.execute(
            "INSERT INTO thumbnails(asset_id,cache_path,spec,source_modified_at,source_size,status,updated_at)
             VALUES(?1,?2,'grid',1,10,'ready','now')",
            params![asset, thumb.to_string_lossy()],
        ).expect("thumbnail row");
        connection.execute(
            "INSERT INTO thumbnails(asset_id,cache_path,spec,source_modified_at,source_size,status,updated_at)
             VALUES(?1,?2,'other',1,10,'ready','now')",
            params![asset, paths.thumbnail_dir.join("absent.jpg").to_string_lossy()],
        ).expect("missing thumbnail row");
        connection
            .execute(
                "INSERT INTO analysis_jobs(id,library_id,job_type,status,created_at,updated_at)
             VALUES('fixture-job',?1,'semantic_classification','queued','now','now')",
                [library],
            )
            .expect("queued job");
        drop(connection);
        let original_id = repository.catalog_id().expect("catalog id");
        assert!(preview_backup(&repository, &paths, &originals).is_err());
        let mut changed = preview_backup(&repository, &paths, &outputs).expect("preview");
        changed.estimated_bytes += 1;
        assert!(
            execute(&repository, &paths, &changed).is_err(),
            "tampered plan"
        );
        assert!(!Path::new(&changed.destination_path).exists());
        let backup = preview_backup(&repository, &paths, &outputs).expect("backup preview");
        execute(&repository, &paths, &backup).expect("backup");
        assert!(
            execute(&repository, &paths, &backup).is_err(),
            "no overwrite"
        );
        let restore = preview_restore(
            &repository,
            &paths,
            Path::new(&backup.destination_path),
            &outputs,
        )
        .expect("restore preview");
        execute(&repository, &paths, &restore).expect("restore");
        let restored_dir = PathBuf::from(&restore.destination_path);
        let restored = Repository::new(restored_dir.join(DATABASE));
        let restored_id = restored.catalog_id().expect("restored id");
        assert_ne!(original_id, restored_id);
        let restored_db = Connection::open(restored_dir.join(DATABASE)).expect("restored catalog");
        let (path, status): (String, String) = (
            restored_db
                .query_row(
                    "SELECT cache_path FROM thumbnails WHERE asset_id=?1 AND spec='grid'",
                    [asset],
                    |row| row.get(0),
                )
                .expect("thumbnail path"),
            restored_db
                .query_row(
                    "SELECT status FROM analysis_jobs WHERE id='fixture-job'",
                    [],
                    |row| row.get(0),
                )
                .expect("job status"),
        );
        assert!(Path::new(&path).starts_with(&restored_dir));
        assert_eq!(
            fs::read(path).expect("restored thumbnail"),
            b"thumbnail fixture"
        );
        assert_eq!(status, "cancelled");
        let missing_status: String = restored_db
            .query_row(
                "SELECT status FROM thumbnails WHERE asset_id=?1 AND spec='other'",
                [asset],
                |row| row.get(0),
            )
            .expect("missing thumbnail status");
        assert_eq!(missing_status, "missing");
        assert_eq!(
            fs::read(original).expect("original unchanged"),
            b"original fixture"
        );
    }

    #[test]
    fn manifest_rejects_path_escape_and_linked_cache() {
        let temp = tempfile::tempdir().expect("temporary fixture");
        let manifest = BackupManifest {
            version: 1,
            schema_version: 19,
            catalog_id: Uuid::new_v4().to_string(),
            database_blake3: "unused".into(),
            files: vec![CacheEntry {
                directory: "thumbnails".into(),
                name: "../outside.jpg".into(),
                size: 1,
                blake3: "unused".into(),
            }],
        };
        write_new(
            &temp.path().join(MANIFEST),
            &serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        assert!(read_manifest(temp.path()).is_err());
        assert!(!safe_name("a/../outside.jpg"));
        #[cfg(unix)]
        {
            let outside = temp.path().join("outside.jpg");
            fs::write(&outside, b"fixture").unwrap();
            let link = temp.path().join("link.jpg");
            std::os::unix::fs::symlink(outside, &link).unwrap();
            assert!(open_regular(&link).is_err());
        }
    }
}
