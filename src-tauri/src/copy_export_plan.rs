//! Immutable v2 original-file copy plans.
//!
//! Planning reads the complete query scope from one SQLite snapshot, freezes
//! source metadata and content fingerprints, and never writes to source files.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{Datelike, NaiveDateTime};

use crate::copy_export_time::{ResolvedTime, UNKNOWN_FLAT_PREFIX, UNKNOWN_FOLDER, resolve_time};
use crate::db::Repository;
use crate::error::{AppError, AppResult, display_path};
use crate::export_file_safety::{DurableFileIdentity, FileOperationService, ProtectedRoot};
use crate::models::{
    CopyExportConflictPolicy, CopyExportLayout, CopyPlanIssue, CopyPlanItemStatus, CopyPlanStatus,
    CopyTimeSource, CreateOrganizationPlanV2Request, MissingCaptureTimePolicy,
    OrganizationPlanItemV2, OrganizationPlanScopeV2, OrganizationPlanSummaryV2, OrganizationPlanV2,
    OrganizationTreeNode,
};
use crate::source_identity::{identity_key, is_same_or_descendant, paths_overlap};

const ITEM_PAGE_SIZE: u32 = 120;
const MAX_SEGMENT_UTF16_UNITS: usize = 255;
const MAX_PATH_UTF16_UNITS: usize = 260;

/// Rule versions this planner understands. Version 1 stays readable so saved
/// plans keep working; version 2 adds layouts, time provenance and naming.
const SUPPORTED_RULE_VERSIONS: &[&str] = &["copy-export-rules-v1", "copy-export-rules-v2"];

pub fn build_plan_v2(
    repository: &Repository,
    request: &CreateOrganizationPlanV2Request,
    target_parent_path: &Path,
    target_parent_identity: &DurableFileIdentity,
    protected_roots: &[ProtectedRoot],
) -> AppResult<OrganizationPlanV2> {
    if !SUPPORTED_RULE_VERSIONS.contains(&request.rules.version.as_str()) {
        return Err(AppError::user_facing(
            "unsupported_rules_version",
            "预览规则版本不受支持",
            format!(
                "这份预览使用规则版本 {}，当前应用只支持 {}。",
                request.rules.version,
                SUPPORTED_RULE_VERSIONS.join(" 和 "),
            ),
            "请重新生成预览；若它来自更旧的版本，请升级应用后再打开。",
        ));
    }
    if !target_parent_path.is_absolute() || !target_parent_path.is_dir() {
        return Err(AppError::InvalidRoot(target_parent_path.to_path_buf()));
    }
    if let Err(detail) = crate::copy_export_naming::validate_rules(&request.rules.file_name) {
        return Err(AppError::user_facing(
            "invalid_file_name_rules",
            "命名设置无法使用",
            detail,
            "请重新选择日期/时间格式、连接符或前缀后重试。",
        ));
    }

    let mut scope = request.scope.clone();
    if let OrganizationPlanScopeV2::Query { query } = &mut scope {
        query.page = 1;
        query.page_size = ITEM_PAGE_SIZE;
    }
    let snapshot = repository.snapshot_organization_scope_v2(&scope)?;
    let source_root_count = snapshot
        .assets
        .iter()
        .map(|item| identity_key(&item.source_root_path))
        .collect::<HashSet<_>>()
        .len();
    let target_root = target_parent_path.join(&request.target.child_name);
    let target_root_text = path_to_string(&target_root);
    let target_parent_text = path_to_string(target_parent_path);
    let mut global_issues = Vec::new();
    let child_valid = valid_segment(&request.target.child_name);
    if !child_valid {
        global_issues.push(issue(
            "invalid_target_child",
            None,
            None,
            Some(target_root_text.clone()),
            "目标文件夹名称不符合 Windows 路径规则。",
        ));
    }
    match fs::symlink_metadata(&target_root) {
        Ok(_) => global_issues.push(issue(
            "target_exists",
            None,
            None,
            Some(target_root_text.clone()),
            "目标文件夹已存在；复制计划只允许创建全新的目录。",
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => global_issues.push(issue(
            "target_unavailable",
            None,
            None,
            Some(target_root_text.clone()),
            &format!("无法检查目标文件夹：{error}"),
        )),
    }
    let target_key = identity_key(&target_root);
    if let Some(root) = protected_roots
        .iter()
        .find(|root| paths_overlap(&identity_key(&root.path), &target_key))
    {
        global_issues.push(issue(
            "target_overlaps_protected_root",
            None,
            Some(path_to_string(&root.path)),
            Some(target_root_text.clone()),
            &format!(
                "目标位置 {} 位于 {} 之内或与之相同；请选择受保护目录之外的位置。",
                display_path(&target_root),
                display_path(&root.path),
            ),
        ));
    }

    let file_service = FileOperationService;
    let mut assigned_targets = HashSet::new();
    let mut items = Vec::with_capacity(snapshot.assets.len());
    for (index, source) in snapshot.assets.into_iter().enumerate() {
        let source_path = PathBuf::from(&source.asset.absolute_path);
        let source_root_path = source.source_root_path;
        let normalized_owner_relative = normalize_owner_relative(&source.asset.relative_path);
        let source_relative_path = normalized_owner_relative
            .clone()
            .unwrap_or_else(|| normalized_relative(&source.asset.relative_path));
        let root_key = identity_key(&source_root_path);
        let root = protected_roots
            .iter()
            .find(|candidate| identity_key(&candidate.path) == root_key);
        let root_identity = root.and_then(|candidate| candidate.identity.clone());
        let expected_source_path =
            source_root_path.join(source_relative_path.replace('/', std::path::MAIN_SEPARATOR_STR));
        let source_path_key = identity_key(&source_path);
        let owner_path_valid = normalized_owner_relative.is_some()
            && is_same_or_descendant(&root_key, &source_path_key)
            && identity_key(&expected_source_path) == source_path_key;
        let source_metadata = owner_path_valid
            .then(|| file_service.inspect_source_metadata(&source_path).ok())
            .flatten();
        let mut issues = Vec::new();

        if source.asset.file_status != "present" || source.asset.scan_status == "failed" {
            issues.push(issue(
                "source_not_copyable",
                Some(source.asset.id),
                Some(source.asset.absolute_path.clone()),
                None,
                "来源文件没有可用的成功扫描快照。",
            ));
        }
        if root.is_none() {
            issues.push(issue(
                "source_root_unavailable",
                Some(source.asset.id),
                Some(source.asset.absolute_path.clone()),
                None,
                "来源目录未能通过当前安全边界核验。",
            ));
        }
        if !owner_path_valid {
            issues.push(issue(
                "source_path_outside_owner_root",
                Some(source.asset.id),
                Some(source.asset.absolute_path.clone()),
                None,
                "来源绝对路径与所属Source根目录和相对路径不一致。",
            ));
        }
        if !valid_blake3(&source.fingerprint_blake3) {
            issues.push(issue(
                "source_fingerprint_unavailable",
                Some(source.asset.id),
                Some(source.asset.absolute_path.clone()),
                None,
                "目录中没有有效的完整文件指纹；请重新扫描来源。",
            ));
        }
        let source_file_identity = source_metadata
            .as_ref()
            .and_then(|metadata| metadata.identity.clone());
        if source_file_identity.is_none() {
            issues.push(issue(
                "durable_source_identity_unavailable",
                Some(source.asset.id),
                Some(source.asset.absolute_path.clone()),
                None,
                "当前平台无法取得可持久核验的来源文件身份。",
            ));
        }
        if let Some(metadata) = &source_metadata {
            let stored_size = source.asset.file_size.max(0) as u64;
            let stored_modified = source.asset.modified_at;
            if metadata.size_bytes != stored_size
                || modified_time_unix_millis(metadata.modified_time) != Some(stored_modified)
            {
                issues.push(issue(
                    "source_changed_since_scan",
                    Some(source.asset.id),
                    Some(source.asset.absolute_path.clone()),
                    None,
                    "来源文件大小或修改时间已变化；请重新扫描后再创建计划。",
                ));
            }
        } else {
            issues.push(issue(
                "source_unavailable",
                Some(source.asset.id),
                Some(source.asset.absolute_path.clone()),
                None,
                "无法读取来源文件元数据。",
            ));
        }

        let mut status = if issues.is_empty() {
            CopyPlanItemStatus::Ready
        } else {
            CopyPlanItemStatus::Blocked
        };
        if source_relative_path.is_empty() {
            issues.push(issue(
                "source_relative_path_invalid",
                Some(source.asset.id),
                Some(source.asset.absolute_path.clone()),
                None,
                "数据库中的来源相对路径无效。",
            ));
            status = CopyPlanItemStatus::Blocked;
        }

        let basename = Path::new(&source_relative_path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let source_directory = parent_relative(&source_relative_path);
        let always_namespace = request.rules.layout == CopyExportLayout::LibraryFolder;
        let source_namespace = if always_namespace || source_root_count > 1 {
            Some(library_folder_name(
                &source_root_path,
                source.asset.library_id,
            ))
        } else {
            None
        };
        let resolved = resolve_time(
            source.asset.capture_time.as_deref(),
            &basename,
            source.asset.modified_at,
            request.rules.missing_capture_time_policy,
        );
        let ordinal = index as u32 + 1;
        let rendered = crate::copy_export_naming::render_file_name(
            &request.rules.file_name,
            &source.asset,
            ordinal,
            &resolved,
        );
        let effective_basename = match rendered {
            Ok(name) => name.file_name,
            Err(error) => {
                issues.push(issue(
                    "invalid_file_name",
                    Some(source.asset.id),
                    Some(source.asset.absolute_path.clone()),
                    None,
                    &error.user_detail(),
                ));
                status = CopyPlanItemStatus::Blocked;
                basename.clone()
            }
        };
        let decision = decide_layout(
            &request.rules,
            &resolved,
            &source_directory,
            &effective_basename,
        );
        if let Some((code, detail)) = decision.issue {
            issues.push(issue(
                code,
                Some(source.asset.id),
                Some(source.asset.absolute_path.clone()),
                None,
                detail,
            ));
        }
        if let Some(next) = decision.status {
            status = next;
        }
        let relative = join_namespace(
            source_namespace.as_deref(),
            &join_directory(&decision.directory, &decision.file_name),
        );

        for global_issue in &global_issues {
            issues.push(global_issue.clone());
            status = CopyPlanItemStatus::Blocked;
        }
        let target_relative_path = if status == CopyPlanItemStatus::Skipped {
            relative.clone()
        } else {
            resolve_collisions(
                &relative,
                source.asset.id,
                &source.fingerprint_blake3,
                request.rules.conflict_policy,
                &mut assigned_targets,
                &mut issues,
                &mut status,
            )
        };
        if !target_relative_path.is_empty()
            && !valid_relative_path(&target_relative_path, &target_root_text)
        {
            issues.push(issue(
                "invalid_target_path",
                Some(source.asset.id),
                Some(source.asset.absolute_path.clone()),
                Some(path_to_string(&target_root.join(&target_relative_path))),
                "生成的目标路径包含非法、保留或过长的 Windows 路径段。",
            ));
            status = CopyPlanItemStatus::Blocked;
        }
        let target_path = if target_relative_path.is_empty() {
            String::new()
        } else {
            path_to_string(&target_root.join(&target_relative_path))
        };
        let final_file_name = Path::new(&target_relative_path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| decision.file_name.clone());
        let source_size = source.asset.file_size.max(0) as u64;
        items.push(OrganizationPlanItemV2 {
            ordinal: index as u32,
            asset_id: source.asset.id,
            library_id: source.asset.library_id,
            source_root_path: path_to_string(&source_root_path),
            source_root_identity: root_identity,
            source_path: source.asset.absolute_path,
            source_relative_path,
            source_file_identity,
            source_fingerprint_blake3: source.fingerprint_blake3,
            source_size,
            source_modified_at: source.asset.modified_at,
            source_modified_filetime: source_metadata
                .as_ref()
                .map(|metadata| metadata.modified_time)
                .unwrap_or_default(),
            capture_time: source.asset.capture_time,
            classification_revision: source.classification_revision,
            target_relative_path,
            target_path,
            status,
            issues,
            time_source: resolved.source,
            effective_time: resolved.text(),
            target_file_name: final_file_name,
            camera_model: source
                .asset
                .camera_model
                .clone()
                .or_else(|| source.asset.camera_make.clone()),
            lens_model: source.asset.lens_model.clone(),
            rating: source.asset.rating,
            category: source
                .asset
                .classification
                .primary_category
                .effective
                .clone(),
        });
    }

    let mut summary_issues = global_issues;
    for missing_id in snapshot.missing_explicit_asset_ids {
        summary_issues.push(issue(
            "explicit_asset_missing",
            Some(missing_id),
            None,
            None,
            "所选文件已不在目录中；计划被阻止以免静默漏项。",
        ));
    }
    let matched_count = items.len() as u64
        + summary_issues
            .iter()
            .filter(|issue| issue.code == "explicit_asset_missing")
            .count() as u64;
    let eligible_count = items
        .iter()
        .filter(|item| item.status == CopyPlanItemStatus::Ready)
        .count() as u64;
    let skipped_count = items
        .iter()
        .filter(|item| item.status == CopyPlanItemStatus::Skipped)
        .count() as u64;
    let blocked_count = items
        .iter()
        .filter(|item| item.status == CopyPlanItemStatus::Blocked)
        .count() as u64
        + summary_issues
            .iter()
            .filter(|issue| issue.code == "explicit_asset_missing")
            .count() as u64;
    let estimated_bytes = items
        .iter()
        .filter(|item| item.status == CopyPlanItemStatus::Ready)
        .map(|item| item.source_size)
        .fold(0_u64, u64::saturating_add);
    let status = if blocked_count > 0 {
        CopyPlanStatus::Blocked
    } else {
        CopyPlanStatus::Ready
    };
    let tree = build_tree(&request.target.child_name, &items);
    let plan_id = uuid::Uuid::new_v4().to_string();
    let created_at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let snapshot_blake3 = plan_snapshot_hash(
        &scope,
        &request.rules,
        &target_parent_text,
        target_parent_identity,
        protected_roots,
        &items,
    )?;
    let summary = OrganizationPlanSummaryV2 {
        plan_id,
        revision: "copy-export-plan-v2".into(),
        status,
        scope,
        target_root: target_root_text,
        matched_count,
        eligible_count,
        skipped_count,
        blocked_count,
        estimated_bytes,
        issues: summary_issues,
        snapshot_blake3,
        created_at,
        rules: request.rules.clone(),
        tree,
        filename_time_count: count_time_source(&items, CopyTimeSource::Filename),
        modified_time_count: count_time_source(&items, CopyTimeSource::Modified),
        unknown_time_count: count_time_source(&items, CopyTimeSource::Unknown),
    };
    let item_total = items.len() as u64;
    Ok(OrganizationPlanV2 {
        summary,
        items,
        item_total,
        item_page: 1,
        item_page_size: ITEM_PAGE_SIZE,
    })
}

/// Outcome of mapping one source file onto the target folder tree.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LayoutDecision {
    directory: String,
    file_name: String,
    status: Option<CopyPlanItemStatus>,
    issue: Option<(&'static str, &'static str)>,
}

fn decide_layout(
    rules: &crate::models::CopyExportRules,
    resolved: &ResolvedTime,
    source_directory: &str,
    basename: &str,
) -> LayoutDecision {
    let mut decision = LayoutDecision {
        directory: source_directory.to_string(),
        file_name: basename.to_string(),
        status: None,
        issue: None,
    };
    match rules.layout {
        CopyExportLayout::PreserveOriginal | CopyExportLayout::LibraryFolder => {}
        CopyExportLayout::Flat => {
            decision.directory = String::new();
            if !resolved.is_known() && rules.mark_unknown_time_in_flat {
                decision.file_name = format!("{UNKNOWN_FLAT_PREFIX}{basename}");
            }
        }
        CopyExportLayout::CaptureYear
        | CopyExportLayout::CaptureYearMonth
        | CopyExportLayout::CaptureYearMonthDay => match resolved.naive {
            Some(time) => decision.directory = date_directory(rules.layout, time),
            None => match rules.missing_capture_time_policy {
                MissingCaptureTimePolicy::Block => {
                    decision.issue = Some((
                        "capture_time_missing",
                        "拍摄时间缺失，无法按日期组织；请改用“用文件名时间”或“放入未知日期”。",
                    ));
                    decision.status = Some(CopyPlanItemStatus::Blocked);
                }
                MissingCaptureTimePolicy::Skip => {
                    decision.issue = Some((
                        "capture_time_missing_skipped",
                        "拍摄时间缺失，按规则跳过此文件。",
                    ));
                    decision.status = Some(CopyPlanItemStatus::Skipped);
                    decision.directory = UNKNOWN_FOLDER.to_string();
                }
                MissingCaptureTimePolicy::PreserveOriginalFolders
                | MissingCaptureTimePolicy::FilenameThenPreserveOriginalFolders => {}
                MissingCaptureTimePolicy::UnknownFolder
                | MissingCaptureTimePolicy::FilenameThenUnknownFolder
                | MissingCaptureTimePolicy::ModifiedTime => {
                    decision.directory = UNKNOWN_FOLDER.to_string();
                }
            },
        },
    }
    decision
}

fn count_time_source(items: &[OrganizationPlanItemV2], source: CopyTimeSource) -> u64 {
    items
        .iter()
        .filter(|item| item.time_source == source)
        .count() as u64
}

/// Directory part of a `/`-separated relative path, without the file name.
fn parent_relative(relative: &str) -> String {
    relative
        .rsplit_once('/')
        .map(|(parent, _)| parent.to_string())
        .unwrap_or_default()
}

fn library_folder_name(source_root_path: &Path, library_id: i64) -> String {
    let namespace = source_root_path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Source".into());
    format!("{namespace} ({library_id})")
}

fn date_directory(layout: CopyExportLayout, time: NaiveDateTime) -> String {
    match layout {
        CopyExportLayout::CaptureYear => format!("{:04}", time.year()),
        CopyExportLayout::CaptureYearMonth => format!("{:04}/{:02}", time.year(), time.month()),
        CopyExportLayout::CaptureYearMonthDay => {
            format!("{:04}/{:02}/{:02}", time.year(), time.month(), time.day())
        }
        _ => String::new(),
    }
}

fn join_directory(directory: &str, file_name: &str) -> String {
    if directory.is_empty() {
        file_name.to_string()
    } else {
        format!("{directory}/{file_name}")
    }
}

fn resolve_collisions(
    original: &str,
    asset_id: i64,
    fingerprint: &str,
    policy: CopyExportConflictPolicy,
    assigned: &mut HashSet<String>,
    issues: &mut Vec<CopyPlanIssue>,
    status: &mut CopyPlanItemStatus,
) -> String {
    let key = identity_key(Path::new(original));
    if assigned.insert(key) {
        return original.to_owned();
    }
    match policy {
        CopyExportConflictPolicy::Block => {
            issues.push(issue(
                "target_conflict",
                Some(asset_id),
                None,
                Some(original.into()),
                "两个来源文件映射到同一目标路径。",
            ));
            *status = CopyPlanItemStatus::Blocked;
            original.to_owned()
        }
        CopyExportConflictPolicy::Skip => {
            issues.push(issue(
                "target_conflict_skipped",
                Some(asset_id),
                None,
                Some(original.into()),
                "目标路径已被前一个文件占用，按规则跳过此文件。",
            ));
            *status = CopyPlanItemStatus::Skipped;
            original.to_owned()
        }
        CopyExportConflictPolicy::Sequence => {
            for number in 2_u32..=100_000 {
                let candidate = insert_suffix(original, &format!(" ({number})"));
                if assigned.insert(identity_key(Path::new(&candidate))) {
                    return candidate;
                }
            }
            *status = CopyPlanItemStatus::Blocked;
            original.to_owned()
        }
        CopyExportConflictPolicy::ShortHash => {
            let digest = blake3::hash(format!("{asset_id}:{fingerprint}").as_bytes())
                .to_hex()
                .to_string();
            let candidate = insert_suffix(original, &format!("~{}", &digest[..8]));
            if assigned.insert(identity_key(Path::new(&candidate))) {
                candidate
            } else {
                *status = CopyPlanItemStatus::Blocked;
                original.to_owned()
            }
        }
    }
}

fn build_tree(root_name: &str, items: &[OrganizationPlanItemV2]) -> OrganizationTreeNode {
    let mut root = OrganizationTreeNode {
        name: root_name.into(),
        relative_path: String::new(),
        file_count: 0,
        byte_count: 0,
        children: Vec::new(),
    };
    for item in items
        .iter()
        .filter(|item| item.status == CopyPlanItemStatus::Ready)
    {
        root.file_count += 1;
        root.byte_count = root.byte_count.saturating_add(item.source_size);
        let mut node = &mut root;
        let mut relative = String::new();
        for segment in item
            .target_relative_path
            .split('/')
            .filter(|part| !part.is_empty())
        {
            if !relative.is_empty() {
                relative.push('/');
            }
            relative.push_str(segment);
            let index = node
                .children
                .iter()
                .position(|child| child.name == segment)
                .unwrap_or_else(|| {
                    node.children.push(OrganizationTreeNode {
                        name: segment.into(),
                        relative_path: relative.clone(),
                        file_count: 0,
                        byte_count: 0,
                        children: Vec::new(),
                    });
                    node.children.len() - 1
                });
            node = &mut node.children[index];
            node.file_count += 1;
            node.byte_count = node.byte_count.saturating_add(item.source_size);
        }
    }
    sort_tree(&mut root);
    root
}

fn sort_tree(node: &mut OrganizationTreeNode) {
    node.children.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(&right.name))
    });
    for child in &mut node.children {
        sort_tree(child);
    }
}

fn plan_snapshot_hash(
    scope: &OrganizationPlanScopeV2,
    rules: &crate::models::CopyExportRules,
    parent_path: &str,
    parent_identity: &DurableFileIdentity,
    protected_roots: &[ProtectedRoot],
    items: &[OrganizationPlanItemV2],
) -> AppResult<String> {
    let snapshot = serde_json::json!({
        "scope": scope,
        "rules": rules,
        "parentPath": parent_path,
        "parentIdentity": parent_identity,
        "protectedRoots": protected_roots,
        "items": items.iter().map(|item| serde_json::json!({
            "item": item,
            "sourceRootIdentity": &item.source_root_identity,
            "sourceFileIdentity": &item.source_file_identity,
            "sourceModifiedFiletime": item.source_modified_filetime,
        })).collect::<Vec<_>>(),
    });
    Ok(blake3::hash(&serde_json::to_vec(&snapshot)?)
        .to_hex()
        .to_string())
}

fn modified_time_unix_millis(modified: u64) -> Option<i64> {
    #[cfg(windows)]
    {
        const WINDOWS_TO_UNIX_EPOCH_100NS: u64 = 116_444_736_000_000_000;
        modified
            .checked_sub(WINDOWS_TO_UNIX_EPOCH_100NS)
            .map(|ticks| (ticks / 10_000).min(i64::MAX as u64) as i64)
    }
    #[cfg(not(windows))]
    {
        Some((modified / 1_000_000).min(i64::MAX as u64) as i64)
    }
}

fn valid_blake3(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_segment(value: &str) -> bool {
    if value.is_empty()
        || value == "."
        || value == ".."
        || value.encode_utf16().count() > MAX_SEGMENT_UTF16_UNITS
        || value.ends_with(' ')
        || value.ends_with('.')
        || value.chars().any(|character| {
            character.is_control()
                || matches!(
                    character,
                    '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
                )
        })
    {
        return false;
    }
    let base = value
        .split('.')
        .next()
        .unwrap_or(value)
        .to_ascii_uppercase();
    if matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return false;
    }
    !(base.len() == 4
        && (base.starts_with("COM") || base.starts_with("LPT"))
        && base.as_bytes()[3].is_ascii_digit()
        && base.as_bytes()[3] != b'0')
}

fn valid_relative_path(relative: &str, root: &str) -> bool {
    if relative.is_empty() || relative.starts_with('/') || relative.starts_with('\\') {
        return false;
    }
    if !relative.split('/').all(valid_segment) {
        return false;
    }
    format!(
        "{root}{}{}",
        std::path::MAIN_SEPARATOR,
        relative.replace('/', std::path::MAIN_SEPARATOR_STR)
    )
    .encode_utf16()
    .count()
        <= MAX_PATH_UTF16_UNITS
}

fn insert_suffix(relative: &str, suffix: &str) -> String {
    let path = Path::new(relative);
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    let filename = path.file_name().unwrap_or_default().to_string_lossy();
    let (stem, extension) = filename
        .rsplit_once('.')
        .filter(|(stem, _)| !stem.is_empty())
        .map(|(stem, extension)| (stem, format!(".{extension}")))
        .unwrap_or((filename.as_ref(), String::new()));
    let next = format!("{stem}{suffix}{extension}");
    parent
        .map(|parent| format!("{}/{next}", parent.to_string_lossy().replace('\\', "/")))
        .unwrap_or(next)
}

fn join_namespace(namespace: Option<&str>, relative: &str) -> String {
    match namespace {
        Some(namespace) if !relative.is_empty() => format!("{namespace}/{relative}"),
        Some(namespace) => namespace.to_owned(),
        None => relative.to_owned(),
    }
}

fn normalized_relative(value: &str) -> String {
    value.replace('\\', "/")
}

/// Normalize only a safe owner-relative path. Separators from the catalog are
/// canonicalized, while absolute paths, drive prefixes, empty segments and
/// traversal components remain invalid and are never silently repaired.
pub fn normalize_owner_relative(value: &str) -> Option<String> {
    let normalized = normalized_relative(value);
    if normalized.is_empty() || normalized.starts_with('/') {
        return None;
    }
    let mut components = normalized.split('/');
    let first = components.next()?;
    if first.is_empty() || first.contains(':') || first == "." || first == ".." {
        return None;
    }
    if components.any(|component| component.is_empty() || component == "." || component == "..") {
        return None;
    }
    Some(normalized)
}

fn path_to_string(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', std::path::MAIN_SEPARATOR_STR)
}

fn issue(
    code: &str,
    asset_id: Option<i64>,
    source_path: Option<String>,
    target_path: Option<String>,
    detail: &str,
) -> CopyPlanIssue {
    CopyPlanIssue {
        code: code.into(),
        detail: detail.into(),
        asset_id,
        source_path,
        target_path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copy_export_time::ResolvedTime;
    use crate::models::{CopyExportRules, CopyTimeSource};

    fn known(text: &str) -> ResolvedTime {
        ResolvedTime {
            naive: Some(chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S").unwrap()),
            source: CopyTimeSource::Exif,
        }
    }

    fn unknown() -> ResolvedTime {
        ResolvedTime {
            naive: None,
            source: CopyTimeSource::Unknown,
        }
    }

    fn rules(layout: CopyExportLayout, policy: MissingCaptureTimePolicy) -> CopyExportRules {
        CopyExportRules {
            layout,
            missing_capture_time_policy: policy,
            ..CopyExportRules::default()
        }
    }

    #[test]
    fn owner_relative_paths_normalize_separators_without_permitting_traversal() {
        assert_eq!(
            normalize_owner_relative(r"旅行\Фото 01.jpg"),
            Some("旅行/Фото 01.jpg".into())
        );
        assert_eq!(normalize_owner_relative("../outside.jpg"), None);
        assert_eq!(normalize_owner_relative(r"旅行\..\outside.jpg"), None);
        assert_eq!(normalize_owner_relative(r"C:\outside.jpg"), None);
        assert_eq!(normalize_owner_relative(r"\rooted.jpg"), None);
        assert_eq!(normalize_owner_relative("folder//photo.jpg"), None);
    }

    #[test]
    fn date_layouts_build_year_month_and_day_folders() {
        let time = known("2024-05-01T14:32:08");
        let policy = MissingCaptureTimePolicy::FilenameThenUnknownFolder;
        assert_eq!(
            decide_layout(
                &rules(CopyExportLayout::CaptureYear, policy),
                &time,
                "trip/day1",
                "IMG_001.jpg"
            )
            .directory,
            "2024"
        );
        assert_eq!(
            decide_layout(
                &rules(CopyExportLayout::CaptureYearMonth, policy),
                &time,
                "trip/day1",
                "IMG_001.jpg"
            )
            .directory,
            "2024/05"
        );
        assert_eq!(
            decide_layout(
                &rules(CopyExportLayout::CaptureYearMonthDay, policy),
                &time,
                "trip/day1",
                "IMG_001.jpg"
            )
            .directory,
            "2024/05/01"
        );
    }

    #[test]
    fn flat_layout_drops_folders_and_marks_unknown_time() {
        let known_decision = decide_layout(
            &rules(
                CopyExportLayout::Flat,
                MissingCaptureTimePolicy::FilenameThenUnknownFolder,
            ),
            &known("2024-05-01T14:32:08"),
            "trip/day1",
            "IMG_001.jpg",
        );
        assert_eq!(known_decision.directory, "");
        assert_eq!(known_decision.file_name, "IMG_001.jpg");

        let unknown_decision = decide_layout(
            &rules(
                CopyExportLayout::Flat,
                MissingCaptureTimePolicy::FilenameThenUnknownFolder,
            ),
            &unknown(),
            "trip/day1",
            "mmexport1769269415044.jpg",
        );
        assert_eq!(unknown_decision.directory, "");
        assert_eq!(
            unknown_decision.file_name,
            "未知时间_mmexport1769269415044.jpg"
        );

        let unmarked = decide_layout(
            &CopyExportRules {
                layout: CopyExportLayout::Flat,
                mark_unknown_time_in_flat: false,
                ..CopyExportRules::default()
            },
            &unknown(),
            "trip/day1",
            "mmexport1769269415044.jpg",
        );
        assert_eq!(unmarked.file_name, "mmexport1769269415044.jpg");
    }

    #[test]
    fn missing_time_policies_map_to_folders_or_statuses() {
        let unknown_folder = decide_layout(
            &rules(
                CopyExportLayout::CaptureYearMonth,
                MissingCaptureTimePolicy::FilenameThenUnknownFolder,
            ),
            &unknown(),
            "trip/day1",
            "IMG_001.jpg",
        );
        assert_eq!(unknown_folder.directory, UNKNOWN_FOLDER);
        assert_eq!(unknown_folder.status, None);

        let preserved = decide_layout(
            &rules(
                CopyExportLayout::CaptureYearMonth,
                MissingCaptureTimePolicy::FilenameThenPreserveOriginalFolders,
            ),
            &unknown(),
            "trip/day1",
            "IMG_001.jpg",
        );
        assert_eq!(preserved.directory, "trip/day1");
        assert_eq!(preserved.status, None);

        let blocked = decide_layout(
            &rules(
                CopyExportLayout::CaptureYearMonth,
                MissingCaptureTimePolicy::Block,
            ),
            &unknown(),
            "trip/day1",
            "IMG_001.jpg",
        );
        assert_eq!(blocked.status, Some(CopyPlanItemStatus::Blocked));
        assert_eq!(
            blocked.issue.map(|(code, _)| code),
            Some("capture_time_missing")
        );

        let skipped = decide_layout(
            &rules(
                CopyExportLayout::CaptureYearMonth,
                MissingCaptureTimePolicy::Skip,
            ),
            &unknown(),
            "trip/day1",
            "IMG_001.jpg",
        );
        assert_eq!(skipped.status, Some(CopyPlanItemStatus::Skipped));
    }

    #[test]
    fn preserve_and_library_layouts_keep_original_folders() {
        for layout in [
            CopyExportLayout::PreserveOriginal,
            CopyExportLayout::LibraryFolder,
        ] {
            let decision = decide_layout(
                &rules(layout, MissingCaptureTimePolicy::Block),
                &unknown(),
                "trip/day1",
                "IMG_001.jpg",
            );
            assert_eq!(decision.directory, "trip/day1");
            assert_eq!(decision.status, None);
        }
    }

    #[test]
    fn parent_and_directory_helpers_join_segments_once() {
        assert_eq!(parent_relative("trip/day1/IMG_001.jpg"), "trip/day1");
        assert_eq!(parent_relative("IMG_001.jpg"), "");
        assert_eq!(join_directory("", "IMG_001.jpg"), "IMG_001.jpg");
        assert_eq!(
            join_directory("2024/05", "IMG_001.jpg"),
            "2024/05/IMG_001.jpg"
        );
        assert_eq!(
            join_namespace(Some("照片 (36)"), "2024/05/IMG_001.jpg"),
            "照片 (36)/2024/05/IMG_001.jpg"
        );
    }
}
