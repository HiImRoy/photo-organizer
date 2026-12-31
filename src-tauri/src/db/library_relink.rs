use super::*;
use std::path::Component;
use std::time::UNIX_EPOCH;

use crate::source_identity::{existing_identity, paths_overlap};

#[derive(Debug, Clone)]
pub struct LibraryRelinkResult {
    pub library_count: usize,
    pub asset_count: usize,
    pub old_root: PathBuf,
    pub new_root: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RelinkRoot {
    id: i64,
    path: PathBuf,
    key: String,
    destination: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RelinkAsset {
    id: i64,
    library_id: i64,
    path: PathBuf,
    key: String,
    relative_path: PathBuf,
    size: i64,
    modified_at: i64,
    fingerprint: String,
    file_status: String,
    destination: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RelinkSnapshot {
    roots: Vec<RelinkRoot>,
    assets: Vec<RelinkAsset>,
}

fn relink_error(reason: impl Into<String>) -> AppError {
    AppError::user_facing(
        "library_relink_unsafe",
        "无法更改图库地址",
        reason,
        "请确认选择的是完整迁移后的原图库，且没有正在运行的图库任务。",
    )
}

fn safe_relative(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

fn relink_snapshot(
    connection: &Connection,
    library_id: i64,
    expected_source: Option<&Path>,
    destination: &Path,
) -> AppResult<RelinkSnapshot> {
    let mut statement = connection.prepare(
        "SELECT id, source_path, source_identity_key, status
         FROM libraries WHERE source_identity_key <> '' ORDER BY id",
    )?;
    let all = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                PathBuf::from(row.get::<_, String>(1)?),
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    drop(statement);
    let (_, old_root, old_key, _) = all
        .iter()
        .find(|(id, _, _, _)| *id == library_id)
        .ok_or_else(|| AppError::NotFound(format!("library {library_id}")))?;
    if expected_source.is_some_and(|path| identity_key(path) != *old_key) {
        return Err(relink_error("图库地址已发生变化，请重新确认。"));
    }
    let new_key = identity_key(destination);
    if paths_overlap(old_key, &new_key) {
        return Err(relink_error("新旧图库地址相同或相互包含。"));
    }
    reject_source_root_overlapping_active_output(connection, destination)?;

    let mut roots = Vec::new();
    for (id, path, key, status) in &all {
        if !is_same_or_descendant(old_key, key) {
            continue;
        }
        if identity_key(path) != *key {
            return Err(relink_error("图库的源地址记录不一致。"));
        }
        if status == "scanning" {
            return Err(relink_error("图库正在扫描，请等待任务结束。"));
        }
        let active: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM analysis_jobs WHERE library_id=?1
             AND status IN ('queued','running','paused','cancelling'))",
            [id],
            |row| row.get(0),
        )?;
        if active {
            return Err(relink_error("图库仍有活动任务，请等待任务结束。"));
        }
        let relative = path
            .strip_prefix(old_root)
            .map_err(|_| relink_error("图库的嵌套地址无法与原根目录对应。"))?;
        if *id != library_id && !safe_relative(relative) {
            return Err(relink_error("图库的嵌套地址无效。"));
        }
        roots.push(RelinkRoot {
            id: *id,
            path: path.clone(),
            key: key.clone(),
            destination: if *id == library_id {
                destination.to_path_buf()
            } else {
                destination.join(relative)
            },
        });
    }
    let root_ids: HashSet<i64> = roots.iter().map(|root| root.id).collect();
    for (id, _, key, _) in &all {
        if !root_ids.contains(id) && paths_overlap(key, &new_key) {
            return Err(relink_error("目标地址与其他已登记图库重叠。"));
        }
    }

    let mut asset_query = connection.prepare(
        "SELECT id, absolute_path, asset_identity_key, relative_path,
                file_size, modified_at, fingerprint, file_status
         FROM assets WHERE library_id=?1 ORDER BY id",
    )?;
    let mut collision_query =
        connection.prepare("SELECT id FROM assets WHERE asset_identity_key=?1")?;
    let mut destinations = HashSet::new();
    let mut assets = Vec::new();
    for root in &roots {
        let rows = asset_query.query_map([root.id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                PathBuf::from(row.get::<_, String>(1)?),
                row.get::<_, String>(2)?,
                PathBuf::from(row.get::<_, String>(3)?),
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
            ))
        })?;
        for row in rows {
            let (id, path, key, relative_path, size, modified_at, fingerprint, file_status) = row?;
            if !safe_relative(&relative_path)
                || identity_key(&root.path.join(&relative_path)) != identity_key(&path)
                || key != identity_key(&path)
                || size < 0
            {
                return Err(relink_error("图库中存在无法安全对应的文件路径。"));
            }
            let target = root.destination.join(&relative_path);
            let target_key = identity_key(&target);
            if !destinations.insert(target_key.clone()) {
                return Err(relink_error("多个文件映射到了相同的目标路径。"));
            }
            let collision: Option<i64> = collision_query
                .query_row([&target_key], |row| row.get(0))
                .optional()?;
            if collision.is_some_and(|other| other != id) {
                return Err(relink_error("目标文件已被其他图库登记。"));
            }
            assets.push(RelinkAsset {
                id,
                library_id: root.id,
                path,
                key,
                relative_path,
                size,
                modified_at,
                fingerprint,
                file_status,
                destination: target,
            });
        }
    }
    Ok(RelinkSnapshot { roots, assets })
}

/// Check the actual destination, including intermediate junctions. Hashing is
/// performed only for confirmation and outside the SQLite write transaction.
fn validate_destination(
    snapshot: &RelinkSnapshot,
    destination: &Path,
    progress: &mut dyn FnMut(usize, usize),
) -> AppResult<Vec<Option<i64>>> {
    let destination_key = identity_key(destination);
    if !snapshot
        .assets
        .iter()
        .any(|asset| asset.file_status != "missing")
    {
        return Err(relink_error("图库没有可用于验证目标地址的文件。"));
    }
    for root in &snapshot.roots {
        let canonical = match std::fs::canonicalize(&root.destination) {
            Ok(path) => path,
            Err(error)
                if error.kind() == std::io::ErrorKind::NotFound
                    && !snapshot.assets.iter().any(|asset| {
                        asset.library_id == root.id && asset.file_status != "missing"
                    }) =>
            {
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        if !canonical.is_dir() || identity_key(&canonical) != identity_key(&root.destination) {
            return Err(relink_error("目标图库包含不可用的链接目录。"));
        }
    }
    let mut modified = Vec::with_capacity(snapshot.assets.len());
    progress(0, snapshot.assets.len());
    for (index, asset) in snapshot.assets.iter().enumerate() {
        let path = &asset.destination;
        if asset.file_status == "missing" {
            match std::fs::symlink_metadata(path) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    // Even absent files must not be mapped through an existing link.
                    let mut ancestor = path.parent();
                    while let Some(parent) = ancestor {
                        match std::fs::canonicalize(parent) {
                            Ok(canonical) => {
                                if identity_key(&canonical) != identity_key(parent) {
                                    return Err(relink_error("目标目录包含链接或目录跳转。"));
                                }
                                break;
                            }
                            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                                ancestor = parent.parent();
                            }
                            Err(error) => return Err(error.into()),
                        }
                    }
                    modified.push(None);
                    if (index + 1) % 100 == 0 || index + 1 == snapshot.assets.len() {
                        progress(index + 1, snapshot.assets.len());
                    }
                    continue;
                }
                Err(error) => return Err(error.into()),
                Ok(_) => {}
            }
        }
        let canonical = std::fs::canonicalize(path)
            .map_err(|_| relink_error(format!("找不到或无法读取目标文件 {}。", path.display())))?;
        let canonical_key = identity_key(&canonical);
        if canonical_key != identity_key(path)
            || !is_same_or_descendant(&destination_key, &canonical_key)
        {
            return Err(relink_error(format!(
                "目标文件经过了链接或目录跳转：{}。",
                path.display()
            )));
        }
        let metadata = std::fs::metadata(path)?;
        if !metadata.is_file() || metadata.len() != asset.size as u64 {
            return Err(relink_error(format!(
                "目标文件大小不匹配：{}。",
                path.display()
            )));
        }
        let timestamp = |metadata: &std::fs::Metadata| {
            metadata
                .modified()
                .ok()
                .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
                .map(|value| value.as_millis().min(i64::MAX as u128) as i64)
                .unwrap_or(0)
        };
        let modified_at = timestamp(&metadata);
        let fingerprint = crate::scanner::hash_file(path)?;
        let after = std::fs::metadata(path)?;
        if fingerprint != asset.fingerprint
            || after.len() != metadata.len()
            || timestamp(&after) != modified_at
            || identity_key(&std::fs::canonicalize(path)?) != canonical_key
        {
            return Err(relink_error(format!(
                "目标文件内容不匹配或已变化：{}。",
                path.display()
            )));
        }
        modified.push(Some(modified_at));
        if (index + 1) % 100 == 0 || index + 1 == snapshot.assets.len() {
            progress(index + 1, snapshot.assets.len());
        }
    }
    Ok(modified)
}

impl Repository {
    pub fn relink_library(
        &self,
        library_id: i64,
        expected_source_path: &Path,
        new_root: &Path,
        mut progress: impl FnMut(usize, usize),
    ) -> AppResult<LibraryRelinkResult> {
        let destination = existing_identity(new_root)?.source_path;
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let snapshot = relink_snapshot(
            &transaction,
            library_id,
            Some(expected_source_path),
            &destination,
        )?;
        transaction.commit()?;
        let modified = validate_destination(&snapshot, &destination, &mut progress)?;

        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current = relink_snapshot(
            &transaction,
            library_id,
            Some(expected_source_path),
            &destination,
        )?;
        if current != snapshot {
            return Err(relink_error("验证期间图库记录发生变化，请重新确认。"));
        }
        {
            let mut update_root = transaction.prepare(
                "UPDATE libraries SET root_path=?2, source_path=?2, source_identity_key=?3 WHERE id=?1",
            )?;
            for root in &snapshot.roots {
                update_root.execute(params![
                    root.id,
                    root.destination.to_string_lossy(),
                    identity_key(&root.destination),
                ])?;
            }
            let mut update_asset = transaction.prepare(
                "UPDATE assets SET absolute_path=?2, asset_identity_key=?3,
                    modified_at=COALESCE(?4, modified_at)
                 WHERE id=?1",
            )?;
            let mut update_thumbnail = transaction
                .prepare("UPDATE thumbnails SET source_modified_at=?2 WHERE asset_id=?1")?;
            for (asset, modified_at) in snapshot.assets.iter().zip(modified) {
                update_asset.execute(params![
                    asset.id,
                    asset.destination.to_string_lossy(),
                    identity_key(&asset.destination),
                    if asset.file_status == "missing" {
                        None
                    } else {
                        modified_at
                    },
                ])?;
                if asset.file_status != "missing" {
                    update_thumbnail.execute(params![asset.id, modified_at])?;
                }
            }
        }
        rebuild_library_hierarchy(&transaction)?;
        // Saved export plans contain frozen source paths and must be rebuilt.
        for root in &snapshot.roots {
            transaction.execute(
                "UPDATE organization_plans_v2 SET status='stale', updated_at=?2
                 WHERE status='ready' AND id IN (
                     SELECT plan_id FROM organization_plan_items_v2 WHERE library_id=?1
                 )",
                params![root.id, now()],
            )?;
        }
        transaction.commit()?;
        Ok(LibraryRelinkResult {
            library_count: snapshot.roots.len(),
            asset_count: snapshot.assets.len(),
            old_root: snapshot
                .roots
                .iter()
                .find(|root| root.id == library_id)
                .unwrap()
                .path
                .clone(),
            new_root: destination,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture {
        _temp: tempfile::TempDir,
        repository: Repository,
        old_root: PathBuf,
        new_root: PathBuf,
        library_id: i64,
        asset_id: i64,
        child_id: i64,
    }

    fn fixture() -> Fixture {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("test-data")
            .join(".tmp")
            .join("library-relink");
        std::fs::create_dir_all(&root).unwrap();
        let temp = tempfile::Builder::new()
            .prefix("case-")
            .tempdir_in(root)
            .unwrap();
        let base = std::fs::canonicalize(temp.path()).unwrap();
        let old_root = base.join("old 旧图库");
        let new_root = base.join("new Новый图库");
        std::fs::create_dir_all(new_root.join("子目录")).unwrap();
        std::fs::write(new_root.join("照片 01.jpg"), b"photo-one").unwrap();
        std::fs::write(new_root.join("子目录").join("два.png"), b"photo-two").unwrap();
        let new_root = std::fs::canonicalize(new_root).unwrap();
        let repository = Repository::new(base.join("catalog.sqlite3"));
        repository.initialize().unwrap();
        let roots = [old_root.clone(), old_root.join("子目录")]
            .into_iter()
            .map(|source_path| SourceIdentity {
                identity_key: identity_key(&source_path),
                source_path,
            })
            .collect::<Vec<_>>();
        let registered = repository
            .ensure_library_source_roots(&roots, true)
            .unwrap();
        let library_id = registered[0].library_id;
        let child_id = registered[1].library_id;
        let connection = repository.open().unwrap();
        for (id, root, relative, bytes) in [
            (
                library_id,
                old_root.clone(),
                PathBuf::from("照片 01.jpg"),
                &b"photo-one"[..],
            ),
            (
                child_id,
                old_root.join("子目录"),
                PathBuf::from("два.png"),
                &b"photo-two"[..],
            ),
        ] {
            let path = root.join(&relative);
            connection.execute(
                "INSERT INTO assets(library_id, asset_identity_key, absolute_path, relative_path,
                   file_name, extension, file_size, modified_at, fingerprint,
                   first_seen_at, last_seen_at, is_favorite, rating, analysis_status)
                 VALUES(?1, ?2, ?3, ?4, ?5, 'jpg', ?6, 123, ?7, 'then', 'then', 1, 4, 'completed')",
                params![
                    id, identity_key(&path), path.to_string_lossy(), relative.to_string_lossy(),
                    relative.file_name().unwrap().to_string_lossy(), bytes.len() as i64,
                    blake3::hash(bytes).to_hex().to_string(),
                ],
            ).unwrap();
        }
        let asset_id: i64 = connection
            .query_row(
                "SELECT id FROM assets WHERE library_id=?1",
                [library_id],
                |row| row.get(0),
            )
            .unwrap();
        connection.execute(
            "INSERT INTO thumbnails(asset_id, cache_path, spec, source_modified_at, source_size,
               status, updated_at) VALUES(?1, 'cached-thumb', 'test', 123, 9, 'ready', 'then')",
            [asset_id],
        ).unwrap();
        connection.execute(
            "INSERT INTO tone_features(asset_id, brightness_mean, algorithm_version, analyzed_at)
             VALUES(?1, 0.42, 'test', 'then')", [asset_id],
        ).unwrap();
        drop(connection);
        Fixture {
            _temp: temp,
            repository,
            old_root,
            new_root,
            library_id,
            asset_id,
            child_id,
        }
    }

    #[test]
    fn relink_preserves_ids_marks_analysis_and_nested_sources_without_old_files() {
        let f = fixture();
        assert!(!f.old_root.exists());
        let mut progress = Vec::new();
        let result = f
            .repository
            .relink_library(f.library_id, &f.old_root, &f.new_root, |done, total| {
                progress.push((done, total))
            })
            .unwrap();
        assert_eq!((result.library_count, result.asset_count), (2, 2));
        assert_eq!(progress, vec![(0, 2), (2, 2)]);
        assert_eq!(
            f.repository
                .library_source_root(f.child_id)
                .unwrap()
                .unwrap()
                .source_path,
            f.new_root.join("子目录")
        );
        let connection = f.repository.open().unwrap();
        let (path, favorite, rating, status, brightness, cache, modified, thumb_modified): (
            String,
            bool,
            i64,
            String,
            f64,
            String,
            i64,
            i64,
        ) = connection
            .query_row(
                "SELECT a.absolute_path, a.is_favorite, a.rating, a.analysis_status,
                    t.brightness_mean, th.cache_path, a.modified_at, th.source_modified_at
             FROM assets a JOIN tone_features t ON t.asset_id=a.id
             JOIN thumbnails th ON th.asset_id=a.id WHERE a.id=?1",
                [f.asset_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                    ))
                },
            )
            .unwrap();
        assert_eq!(
            identity_key(Path::new(&path)),
            identity_key(&f.new_root.join("照片 01.jpg"))
        );
        assert!(favorite);
        assert_eq!(rating, 4);
        assert_eq!(status, "completed");
        assert_eq!(brightness, 0.42);
        assert_eq!(cache, "cached-thumb");
        assert_eq!(modified, thumb_modified);
    }

    #[test]
    fn relink_rejects_wrong_contents_and_keeps_catalog_unchanged() {
        let f = fixture();
        // Same name and size are insufficient to establish file identity.
        std::fs::write(f.new_root.join("照片 01.jpg"), b"wrong-one").unwrap();
        assert!(
            f.repository
                .relink_library(f.library_id, &f.old_root, &f.new_root, |_, _| {})
                .is_err()
        );
        assert_eq!(
            f.repository
                .library_source_root(f.library_id)
                .unwrap()
                .unwrap()
                .source_path,
            f.old_root
        );
    }

    #[test]
    fn relink_rejects_missing_files_stale_source_and_active_jobs() {
        let f = fixture();
        assert!(
            f.repository
                .relink_library(
                    f.library_id,
                    &f.old_root.join("stale"),
                    &f.new_root,
                    |_, _| {},
                )
                .is_err()
        );
        let connection = f.repository.open().unwrap();
        connection.execute(
            "INSERT INTO analysis_jobs(id, library_id, job_type, status, progress_total, created_at, updated_at)
             VALUES('active-relink', ?1, 'semantic', 'paused', 0, 'now', 'now')", [f.child_id],
        ).unwrap();
        assert!(
            f.repository
                .relink_library(f.library_id, &f.old_root, &f.new_root, |_, _| {})
                .is_err()
        );
        connection
            .execute(
                "UPDATE analysis_jobs SET status='completed' WHERE id='active-relink'",
                [],
            )
            .unwrap();
        std::fs::remove_file(f.new_root.join("子目录").join("два.png")).unwrap();
        assert!(
            f.repository
                .relink_library(f.library_id, &f.old_root, &f.new_root, |_, _| {})
                .is_err()
        );
        assert_eq!(
            f.repository
                .library_source_root(f.library_id)
                .unwrap()
                .unwrap()
                .source_path,
            f.old_root
        );
    }

    #[test]
    fn relink_rejects_traversal_and_registered_destination() {
        let f = fixture();
        let connection = f.repository.open().unwrap();
        connection
            .execute(
                "UPDATE assets SET relative_path='../outside.jpg' WHERE id=?1",
                [f.asset_id],
            )
            .unwrap();
        assert!(
            f.repository
                .relink_library(f.library_id, &f.old_root, &f.new_root, |_, _| {})
                .is_err()
        );
        connection
            .execute(
                "UPDATE assets SET relative_path='照片 01.jpg' WHERE id=?1",
                [f.asset_id],
            )
            .unwrap();
        let target = SourceIdentity {
            source_path: f.new_root.clone(),
            identity_key: identity_key(&f.new_root),
        };
        f.repository
            .ensure_library_source_roots(&[target], true)
            .unwrap();
        assert!(
            f.repository
                .relink_library(f.library_id, &f.old_root, &f.new_root, |_, _| {})
                .is_err()
        );
    }

    #[test]
    fn relink_keeps_missing_records_missing() {
        let f = fixture();
        let connection = f.repository.open().unwrap();
        let missing_id: i64 = connection
            .query_row(
                "SELECT id FROM assets WHERE library_id=?1",
                [f.child_id],
                |row| row.get(0),
            )
            .unwrap();
        connection
            .execute(
                "UPDATE assets SET file_status='missing', scan_status='missing' WHERE id=?1",
                [missing_id],
            )
            .unwrap();
        std::fs::remove_file(f.new_root.join("子目录").join("два.png")).unwrap();
        f.repository
            .relink_library(f.library_id, &f.old_root, &f.new_root, |_, _| {})
            .unwrap();
        let (path, status): (String, String) = connection
            .query_row(
                "SELECT absolute_path, file_status FROM assets WHERE id=?1",
                [missing_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(
            identity_key(Path::new(&path)),
            identity_key(&f.new_root.join("子目录").join("два.png"))
        );
        assert_eq!(status, "missing");
    }
}
