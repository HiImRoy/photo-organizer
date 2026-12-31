use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use chrono::{SecondsFormat, Utc};
use parking_lot::{Condvar, Mutex};
use rusqlite::functions::FunctionFlags;
use rusqlite::types::Value;
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior, params,
    params_from_iter,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::classification::{
    AutoClassification, EffectiveClassification, FIELD_AUXILIARY_TAGS,
    FIELD_DOMINANT_COLOR_CATEGORY, FIELD_PRIMARY_CATEGORY, FIELD_SATURATION_LEVEL, FIELD_TONE,
    ManualClassification, normalize_override_value, normalize_tag_id, resolve_classification,
};
use crate::error::{AppError, AppResult};
use crate::export_file_safety::{
    CommittedTargetIdentity, DurableFileIdentity, FileOperationService,
    FileSnapshot as OperationFileSnapshot, ProtectedRoot,
};
use crate::models::{
    ASSET_QUERY_VERSION, AssetDetail, AssetFilter, AssetGridItem, AssetGroupBy, AssetGroupPage,
    AssetGroupSummary, AssetListItem, AssetNeighborDirection, AssetPage, AssetQuery,
    AssetQueryRoot, AssetSortField, BatchRatingChange, CaptureMetadataField, CaptureMetadataOption,
    ColorPalette, CopyPlanItemStatus, CopyPlanStatus, CreateOrganizationPlanV2Request,
    ExistingAssetSnapshot, FileSnapshot, FolderSummary, LibrarySummary, OrganizationIssue,
    OrganizationIssueSeverity, OrganizationPlan, OrganizationPlanItemV2, OrganizationPlanRecord,
    OrganizationPlanScopeV2, OrganizationPlanSummaryV2, OrganizationPlanV2, ProcessedImage,
    RatingComparison, RecentOrganizationPlanV2, SemanticGroupSummary, SemanticLabelResult,
    SemanticMatchMode, SemanticProgress, SortColorCategory, SortDirection,
};
use crate::semantic::{
    ANALYSIS_VERSION as SEMANTIC_ANALYSIS_VERSION, ExecutionBackend, MODEL_NAME, MODEL_VERSION,
    ModelMetadata, SIGLIP2_ANALYSIS_VERSION, SIGLIP2_LEGACY_ANALYSIS_VERSION_V6,
    SIGLIP2_LEGACY_TAXONOMY_VERSION_V6, SIGLIP2_MODEL_NAME, SIGLIP2_MODEL_VERSION,
    SemanticAnalysisOutput, TAXONOMY_VERSION, canonical_stored_label_id, canonical_subject_id,
    canonical_topic_id, known_display_name_for_label_id,
};
use crate::source_identity::{SourceIdentity, identity_key, is_same_or_descendant};
use crate::subject::{
    ANALYSIS_VERSION as SUBJECT_ANALYSIS_VERSION,
    LEGACY_ANALYSIS_VERSION as SUBJECT_LEGACY_ANALYSIS_VERSION,
    LEGACY_TAXONOMY_VERSION as SUBJECT_LEGACY_TAXONOMY_VERSION, MODEL_NAME as SUBJECT_MODEL_NAME,
    MODEL_VERSION as SUBJECT_MODEL_VERSION, SubjectAnalysisOutput,
    TAXONOMY_VERSION as SUBJECT_TAXONOMY_VERSION,
};

mod library_relink;
pub use library_relink::LibraryRelinkResult;

const INITIAL_MIGRATION: &str = include_str!("../migrations/0001_initial.sql");
const SEMANTIC_MIGRATION: &str = include_str!("../migrations/0002_semantic_workspace.sql");
const ORGANIZATION_MIGRATION: &str = include_str!("../migrations/0003_organization_dry_run.sql");
const LIBRARY_UX_MIGRATION: &str = include_str!("../migrations/0004_library_ux_refinement.sql");
const LIBRARY_SOURCE_MIGRATION: &str =
    include_str!("../migrations/0005_library_source_hierarchy.sql");
const ASSET_IDENTITY_MIGRATION: &str = include_str!("../migrations/0006_asset_global_identity.sql");
const MANUAL_LIBRARY_HIERARCHY_MIGRATION: &str =
    include_str!("../migrations/0007_manual_library_hierarchy.sql");
const ASSET_LIBRARY_ASSIGNMENT_MIGRATION: &str =
    include_str!("../migrations/0008_asset_library_assignments.sql");
const MANUAL_CLASSIFICATION_MIGRATION: &str =
    include_str!("../migrations/0009_manual_classification_overrides.sql");
const MANUAL_ASSET_MARKS_MIGRATION: &str =
    include_str!("../migrations/0010_manual_asset_marks.sql");
const PHOTO_WORKFLOW_MVP_MIGRATION: &str =
    include_str!("../migrations/0011_photo_workflow_mvp.sql");
const SEMANTIC_TAXONOMY_MIGRATION: &str = include_str!("../migrations/0012_semantic_taxonomy.sql");
const PLACES365_EVIDENCE_MIGRATION: &str =
    include_str!("../migrations/0013_places365_evidence.sql");
const SUBJECT_ANALYSIS_MIGRATION: &str = include_str!("../migrations/0014_subject_analysis.sql");
const IMPORT_SUBFOLDER_SCOPE_MIGRATION: &str =
    include_str!("../migrations/0015_import_subfolder_scope.sql");
const UNIFIED_SOURCE_COLLECTION_MIGRATION: &str =
    include_str!("../migrations/0016_unified_source_collection.sql");
const SEMANTIC_ANALYSIS_TAXONOMY_MIGRATION: &str =
    include_str!("../migrations/0017_semantic_analysis_taxonomy.sql");
const CORE_COPY_EXPORT_MIGRATION: &str = include_str!("../migrations/0019_core_copy_export.sql");

const LIBRARY_REMOVAL_BATCH_SIZE: i64 = 256;
const SQLITE_IN_QUERY_BATCH_SIZE: usize = 128;
const MAX_CAPTURE_METADATA_FILTER_VALUES: usize = 1024;
const SUBJECT_UNKNOWN_FILTER_ID: &str = "subject_unknown";
type CopyExportContextHead = (
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    String,
);
type CopyExportJobPageHead = (
    String,
    String,
    String,
    String,
    i64,
    i64,
    i64,
    i64,
    Option<i64>,
    i64,
    String,
    String,
    i64,
);
const EXISTING_ASSET_LOOKUP_SQL: &str =
    "SELECT a.id, a.file_size, a.modified_at, a.analysis_status,
                        t.status, t.cache_path, COALESCE(tf.algorithm_version, cf.algorithm_version)
                 FROM assets a
                 LEFT JOIN thumbnails t ON t.asset_id = a.id AND t.spec = ?2
                 LEFT JOIN tone_features tf ON tf.asset_id = a.id
                 LEFT JOIN color_features cf ON cf.asset_id = a.id
                 WHERE a.asset_identity_key = ?1";

#[derive(Debug, Clone)]
pub struct Repository {
    database_path: PathBuf,
    startup_readiness: Option<Arc<CatalogReadiness>>,
}

#[derive(Debug)]
enum CatalogReadinessState {
    Initializing,
    Ready,
    Failed(String),
}

/// Shared startup barrier for desktop repositories. Tests and command-line
/// tools keep using the immediately-ready `Repository::new` constructor.
#[derive(Debug)]
pub struct CatalogReadiness {
    state: Mutex<CatalogReadinessState>,
    changed: Condvar,
}

impl CatalogReadiness {
    pub fn initializing() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(CatalogReadinessState::Initializing),
            changed: Condvar::new(),
        })
    }

    pub fn ready() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(CatalogReadinessState::Ready),
            changed: Condvar::new(),
        })
    }

    pub fn mark_ready(&self) {
        *self.state.lock() = CatalogReadinessState::Ready;
        self.changed.notify_all();
    }

    pub fn mark_failed(&self, error: String) {
        *self.state.lock() = CatalogReadinessState::Failed(error);
        self.changed.notify_all();
    }

    pub fn wait_until_ready(&self) -> Result<(), String> {
        let mut state = self.state.lock();
        while matches!(*state, CatalogReadinessState::Initializing) {
            self.changed.wait(&mut state);
        }
        match &*state {
            CatalogReadinessState::Ready => Ok(()),
            CatalogReadinessState::Failed(error) => {
                Err(format!("catalog initialization failed: {error}"))
            }
            CatalogReadinessState::Initializing => unreachable!("wait loop completed pending"),
        }
    }

    fn ensure_ready(&self) -> AppResult<()> {
        match &*self.state.lock() {
            CatalogReadinessState::Initializing => Err(AppError::CatalogInitializing),
            CatalogReadinessState::Ready => Ok(()),
            CatalogReadinessState::Failed(error) => {
                Err(AppError::CatalogInitializationFailed(error.clone()))
            }
        }
    }
}

/// Reuses one SQLite connection and its prepared-statement cache for a scan's
/// repeated existing-asset lookups. Each lookup remains an independent
/// autocommit statement so later calls observe commits made by writer
/// connections while this session is alive.
pub struct ExistingAssetLookupSession {
    connection: Connection,
}

impl ExistingAssetLookupSession {
    pub fn find_existing_asset(
        &mut self,
        asset_identity_key: &str,
    ) -> AppResult<Option<ExistingAssetSnapshot>> {
        let mut statement = self.connection.prepare_cached(EXISTING_ASSET_LOOKUP_SQL)?;
        statement
            .query_row(
                params![asset_identity_key, crate::imaging::THUMBNAIL_SPEC],
                |row| {
                    Ok(ExistingAssetSnapshot {
                        id: row.get(0)?,
                        file_size: row.get(1)?,
                        modified_at: row.get(2)?,
                        analysis_status: row.get(3)?,
                        thumbnail_status: row.get(4)?,
                        cache_path: row.get(5)?,
                        analysis_algorithm_version: row.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(AppError::from)
    }
}

#[derive(Debug, Clone)]
pub struct SemanticAssetCandidate {
    pub id: i64,
    pub absolute_path: PathBuf,
    pub analysis_path: PathBuf,
    pub fingerprint: String,
    pub model_name: String,
    pub model_version: String,
    pub analysis_version: String,
    pub taxonomy_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibrarySourceRoot {
    pub library_id: i64,
    pub source_path: PathBuf,
    pub identity_key: String,
}

pub struct ProcessedAssetWrite<'a> {
    pub library_id: i64,
    pub generation: i64,
    pub snapshot: &'a FileSnapshot,
    pub fingerprint: &'a str,
    pub processed: &'a ProcessedImage,
}

pub struct SeenAssetWrite {
    pub asset_id: i64,
    pub library_id: i64,
    pub relative_path: String,
    pub generation: i64,
}

#[derive(Debug, Clone, Default)]
pub struct LibraryRemovalResult {
    pub removed: bool,
    /// Sorted IDs are retained for one-pass cleanup of preview files after the
    /// transaction commits. This is substantially smaller than retaining each
    /// asset's path, fingerprint, and optional thumbnail path.
    pub removed_preview_asset_ids: Vec<i64>,
    pub removed_thumbnail_cache_paths: Vec<PathBuf>,
}

/// Outcome of handing freed SQLite pages back to the filesystem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpaceReclaimReport {
    pub freed_pages: i64,
    pub freed_bytes: i64,
    pub page_size: i64,
    /// `true` when a full `VACUUM` rewrote the file, `false` when incremental
    /// vacuum (or nothing at all) was enough.
    pub vacuumed: bool,
}

/// Frozen database intent consumed by the single safe-copy runner. These are
/// loaded from the immutable plan/job tables, never from live UI state.
#[derive(Debug, Clone)]
pub struct CopyExportJobContext {
    pub job_id: String,
    pub plan_id: String,
    pub target_parent_path: PathBuf,
    pub target_parent_identity: DurableFileIdentity,
    pub target_child_name: String,
    pub target_root_path: PathBuf,
    pub target_root_identity: Option<DurableFileIdentity>,
    pub protected_roots: Vec<ProtectedRoot>,
    pub items: Vec<CopyExportJobItem>,
}

#[derive(Debug, Clone)]
pub struct CopyExportJobItem {
    pub ordinal: u32,
    pub asset_id: i64,
    pub source_path: PathBuf,
    pub source_snapshot: OperationFileSnapshot,
    pub target_relative_path: PathBuf,
    pub state: String,
    pub attempts: u32,
    pub partial_target_identity: Option<DurableFileIdentity>,
    pub partial_snapshot: Option<OperationFileSnapshot>,
    pub output_identity: Option<CommittedTargetIdentity>,
}

#[derive(Debug, Clone)]
pub struct CopyExportJobPage {
    pub job_id: String,
    pub plan_id: String,
    pub target_root: String,
    pub state: String,
    pub progress_completed_items: u64,
    pub progress_total_items: u64,
    pub progress_completed_bytes: u64,
    pub progress_total_bytes: u64,
    pub current_item_ordinal: Option<u32>,
    pub cancel_requested: bool,
    pub created_at: String,
    pub updated_at: String,
    pub item_total: u64,
    pub item_page: u32,
    pub item_page_size: u32,
    pub items: Vec<CopyExportJobPageItem>,
}

#[derive(Debug, Clone)]
pub struct CopyExportJobPageItem {
    pub ordinal: u32,
    pub asset_id: i64,
    pub state: String,
    pub attempts: u32,
    pub target_relative_path: PathBuf,
    pub source_snapshot: OperationFileSnapshot,
    pub partial_target_identity: Option<DurableFileIdentity>,
    pub partial_snapshot: Option<OperationFileSnapshot>,
    pub output_identity: Option<CommittedTargetIdentity>,
}

#[derive(Debug, Clone)]
pub struct RecentCopyExportJobRecord {
    pub job_id: String,
    pub plan_id: String,
    pub target_root: String,
    pub state: String,
    pub progress_completed_items: u64,
    pub progress_total_items: u64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub(crate) struct OrganizationScopeAssetSnapshot {
    pub asset: AssetListItem,
    pub fingerprint_blake3: String,
    pub classification_revision: i64,
    pub source_root_path: PathBuf,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct OrganizationScopeSnapshotV2 {
    pub assets: Vec<OrganizationScopeAssetSnapshot>,
    pub missing_explicit_asset_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyExportPlanBinding {
    pub target_parent_path: PathBuf,
    pub target_parent_identity: DurableFileIdentity,
    pub target_child_name: String,
    pub protected_roots: Vec<ProtectedRoot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogRuntimeIdentity {
    pub catalog_id: String,
    pub instance_epoch: i64,
    pub database_path: PathBuf,
    pub database_file_identity: DurableFileIdentity,
}

pub(crate) fn is_terminal_semantic_job_status(status: &str) -> bool {
    matches!(status, "completed" | "cancelled" | "failed")
}

struct FullAssetPage {
    items: Vec<AssetListItem>,
    total: i64,
    page: u32,
    page_size: u32,
}

struct CatalogBackupSnapshot {
    id: String,
    backup_path: String,
    schema_version: i64,
    purpose: String,
    database_identity: String,
    backup_blake3: String,
    integrity_check: String,
    foreign_key_check_count: i64,
    restore_check: String,
    created_at: String,
    verified_at: String,
}

impl Repository {
    pub fn new(database_path: impl AsRef<Path>) -> Self {
        Self {
            database_path: database_path.as_ref().to_path_buf(),
            startup_readiness: None,
        }
    }

    pub fn new_with_startup_readiness(
        database_path: impl AsRef<Path>,
        startup_readiness: Arc<CatalogReadiness>,
    ) -> Self {
        Self {
            database_path: database_path.as_ref().to_path_buf(),
            startup_readiness: Some(startup_readiness),
        }
    }

    pub fn startup_readiness(&self) -> Arc<CatalogReadiness> {
        self.startup_readiness
            .clone()
            .unwrap_or_else(CatalogReadiness::ready)
    }

    pub fn database_path(&self) -> &Path {
        &self.database_path
    }

    pub fn catalog_id(&self) -> AppResult<String> {
        let connection = self.open()?;
        Ok(connection.query_row(
            "SELECT catalog_id FROM catalog_runtime_state WHERE singleton=1",
            [],
            |row| row.get(0),
        )?)
    }

    pub(crate) fn is_restored_readonly_export_plan(&self, plan_id: &str) -> AppResult<bool> {
        let connection = self.open()?;
        Ok(connection.query_row(
            "SELECT EXISTS(
                SELECT 1 FROM workflow_preferences p, json_each(p.value_json) ids
                WHERE p.key='restored_readonly_export_plans' AND ids.value=?1
            )",
            [plan_id],
            |row| row.get(0),
        )?)
    }

    pub(crate) fn snapshot_catalog_to(&self, destination: &Path) -> AppResult<i64> {
        let connection = self.open()?;
        let version: i64 = connection.query_row(
            "SELECT COALESCE(MAX(version),0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?;
        // The destination is reserved exclusively in a newly created backup directory.
        drop(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(destination)?,
        );
        connection.execute("VACUUM INTO ?1", [destination.to_string_lossy().as_ref()])?;
        verify_catalog_snapshot(destination, version)?;
        Ok(version)
    }

    pub fn catalog_runtime_identity(&self) -> AppResult<CatalogRuntimeIdentity> {
        let connection = self.open()?;
        let (catalog_id, instance_epoch): (String, i64) = connection.query_row(
            "SELECT catalog_id, instance_epoch
             FROM catalog_runtime_state WHERE singleton=1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        // Catalog identity uses a metadata-only shared-open helper because
        // background scanners may keep SQLite connections alive. Source-file
        // leases intentionally retain their stricter share-deny policy.
        drop(connection);
        let database_file_identity = crate::export_file_safety::FileOperationService
            .inspect_shared_file_identity(&self.database_path)?
            .ok_or_else(|| {
                AppError::Io(std::io::Error::new(
                    std::io::ErrorKind::Unsupported,
                    "catalog authorization requires a durable database file identity",
                ))
            })?;
        Ok(CatalogRuntimeIdentity {
            catalog_id,
            instance_epoch,
            database_path: self.database_path.clone(),
            database_file_identity,
        })
    }

    /// Create and record the minimum catalog recovery proof required before
    /// an original-file copy job may begin. No target file is touched here.
    pub fn ensure_copy_recovery_gate(&self) -> AppResult<()> {
        let connection = self.open()?;
        let current: i64 = connection.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?;
        if current < 19 {
            return Err(AppError::InvalidArgument(
                "safe copy is unavailable until the catalog recovery migration is installed".into(),
            ));
        }
        let backup =
            create_verified_catalog_backup(&connection, &self.database_path, current, "pre_copy")?;
        connection.execute(
            "INSERT INTO catalog_backup_records(
                id, backup_path, purpose, schema_version, database_identity,
                backup_blake3, integrity_check, foreign_key_check_count,
                restore_check, created_at, verified_at
             ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                backup.id,
                backup.backup_path,
                backup.purpose,
                backup.schema_version,
                backup.database_identity,
                backup.backup_blake3,
                backup.integrity_check,
                backup.foreign_key_check_count,
                backup.restore_check,
                backup.created_at,
                backup.verified_at,
            ],
        )?;
        Ok(())
    }

    /// Freeze a prepared copy job in SQLite before the runner creates any
    /// filesystem object. The plan must already be immutable and ready.
    pub fn prepare_copy_export_job(
        &self,
        plan_id: &str,
        protected_roots: &[ProtectedRoot],
    ) -> AppResult<CopyExportJobContext> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let plan: Option<(String, String)> = transaction
            .query_row(
                "SELECT target_root_path, status
                 FROM organization_plans_v2 WHERE id=?1",
                [plan_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((target_root, status)) = plan else {
            return Err(AppError::NotFound(format!("organization plan {plan_id}")));
        };
        if status != "ready" {
            return Err(AppError::InvalidArgument(
                "only a ready immutable plan can start a copy job".into(),
            ));
        }
        let blocked: i64 = transaction.query_row(
            "SELECT COUNT(*) FROM organization_plan_items_v2
             WHERE plan_id=?1 AND item_status='blocked'",
            [plan_id],
            |row| row.get(0),
        )?;
        if blocked != 0 {
            return Err(AppError::InvalidArgument(
                "blocked plan items must be resolved before copying".into(),
            ));
        }
        let eligible: i64 = transaction.query_row(
            "SELECT COUNT(*) FROM organization_plan_items_v2
             WHERE plan_id=?1 AND item_status='ready'",
            [plan_id],
            |row| row.get(0),
        )?;
        if eligible == 0 {
            return Err(AppError::InvalidArgument(
                "the plan has no eligible files to copy".into(),
            ));
        }
        let active: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM copy_export_jobs
             WHERE plan_id=?1 AND state IN ('queued','running','cancelling','rolling_back'))",
            [plan_id],
            |row| row.get(0),
        )?;
        if active {
            return Err(AppError::InvalidArgument(
                "this plan already has an active copy job".into(),
            ));
        }

        let job_id = uuid::Uuid::new_v4().to_string();
        let timestamp = now();
        let protected_json = serde_json::to_string(protected_roots)?;
        transaction.execute(
            "INSERT INTO copy_export_jobs(
                id, plan_id, state, target_root_path, protected_roots_json,
                progress_total_items, progress_total_bytes, created_at, updated_at
             ) VALUES(?1, ?2, 'queued', ?3, ?4, ?5,
                 COALESCE((SELECT SUM(source_size) FROM organization_plan_items_v2
                           WHERE plan_id=?2 AND item_status='ready'), 0), ?6, ?6)",
            params![
                job_id,
                plan_id,
                target_root,
                protected_json,
                eligible,
                timestamp
            ],
        )?;
        transaction.execute(
            "INSERT INTO copy_export_job_items(
                job_id, item_ordinal, asset_id, source_path,
                source_file_identity_json, source_fingerprint_blake3, target_path,
                state, created_at, updated_at
             )
             SELECT ?1, ordinal, asset_id, source_path, source_file_identity_json,
                    source_fingerprint_blake3, target_path, 'pending', ?2, ?2
             FROM organization_plan_items_v2
             WHERE plan_id=?3 AND item_status='ready'
             ORDER BY ordinal",
            params![job_id, timestamp, plan_id],
        )?;
        let root_intent: String = transaction.query_row(
            "SELECT json_object(
                    'planId', p.id,
                    'parentPath', p.target_parent_path,
                    'parentIdentity', p.target_parent_identity_json,
                    'childName', p.target_child_name,
                    'targetRoot', p.target_root_path)
             FROM organization_plans_v2 p WHERE p.id=?1",
            [plan_id],
            |row| row.get(0),
        )?;
        transaction.execute(
            "INSERT INTO file_operation_log(
                id, job_id, operation_kind, state, intent_json, created_at
             ) VALUES(?1, ?2, 'create_output_root', 'prepared', ?3, ?4)",
            params![
                uuid::Uuid::new_v4().to_string(),
                job_id,
                root_intent,
                timestamp
            ],
        )?;
        transaction.execute(
            "UPDATE organization_plans_v2 SET status='consumed', updated_at=?2 WHERE id=?1",
            params![plan_id, timestamp],
        )?;
        transaction.commit()?;
        self.load_copy_export_context(&job_id)
    }

    pub fn load_copy_export_context(&self, job_id: &str) -> AppResult<CopyExportJobContext> {
        let connection = self.open()?;
        let head: Option<CopyExportContextHead> = connection
            .query_row(
                "SELECT j.plan_id, p.target_parent_path, p.target_parent_identity_json,
                        p.target_child_name, j.target_root_path,
                        j.target_root_identity_json,
                        CASE WHEN j.protected_roots_json='[]'
                             THEN p.protected_roots_json ELSE j.protected_roots_json END
                 FROM copy_export_jobs j
                 JOIN organization_plans_v2 p ON p.id=j.plan_id
                 WHERE j.id=?1",
                [job_id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                    ))
                },
            )
            .optional()?;
        let Some((
            plan_id,
            parent_path,
            parent_identity_json,
            child_name,
            root_path,
            root_identity_json,
            protected_json,
        )) = head
        else {
            return Err(AppError::NotFound(format!("copy export job {job_id}")));
        };
        let target_parent_identity: DurableFileIdentity =
            serde_json::from_str(&parent_identity_json)?;
        let target_root_identity = root_identity_json
            .map(|json| serde_json::from_str(&json))
            .transpose()?;
        let protected_roots: Vec<ProtectedRoot> = serde_json::from_str(&protected_json)?;

        let mut statement = connection.prepare(
            "SELECT i.item_ordinal, i.asset_id, i.source_path,
                    p.source_file_identity_json, p.source_fingerprint_blake3,
                    p.source_size, p.source_modified_filetime, p.target_relative_path,
                    i.state, i.attempts, i.partial_file_identity_json,
                    i.output_file_identity_json
             FROM copy_export_job_items i
             JOIN organization_plan_items_v2 p
               ON p.plan_id=(SELECT plan_id FROM copy_export_jobs WHERE id=i.job_id)
              AND p.ordinal=i.item_ordinal
             WHERE i.job_id=?1 ORDER BY i.item_ordinal",
        )?;
        let raw = statement
            .query_map([job_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, i64>(9)?,
                    row.get::<_, Option<String>>(10)?,
                    row.get::<_, Option<String>>(11)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut items = Vec::with_capacity(raw.len());
        for (
            ordinal,
            asset_id,
            source_path,
            identity_json,
            blake3,
            size,
            modified,
            target_relative,
            state,
            attempts,
            partial_json,
            output_json,
        ) in raw
        {
            let identity: Option<DurableFileIdentity> = serde_json::from_str(&identity_json)?;
            let partial_value = partial_json
                .map(|json| serde_json::from_str::<serde_json::Value>(&json))
                .transpose()?;
            let partial_snapshot: Option<OperationFileSnapshot> = partial_value
                .as_ref()
                .filter(|value| value.get("blake3").is_some())
                .map(|value| serde_json::from_value(value.clone()))
                .transpose()?;
            let partial_target_identity = if let Some(snapshot) = partial_snapshot.as_ref() {
                snapshot.identity.clone()
            } else {
                partial_value
                    .as_ref()
                    .filter(|value| value.get("volume_serial").is_some())
                    .map(|value| serde_json::from_value(value.clone()))
                    .transpose()?
            };
            items.push(CopyExportJobItem {
                ordinal: u32::try_from(ordinal).map_err(|_| {
                    AppError::InvalidArgument("copy item ordinal is out of range".into())
                })?,
                asset_id,
                source_path: PathBuf::from(source_path),
                source_snapshot: OperationFileSnapshot {
                    identity,
                    size_bytes: u64::try_from(size).unwrap_or_default(),
                    modified_time: u64::try_from(modified).unwrap_or_default(),
                    blake3,
                },
                target_relative_path: PathBuf::from(target_relative),
                state,
                attempts: u32::try_from(attempts).unwrap_or_default(),
                partial_target_identity,
                partial_snapshot,
                output_identity: output_json
                    .map(|json| serde_json::from_str(&json))
                    .transpose()?,
            });
        }
        Ok(CopyExportJobContext {
            job_id: job_id.to_string(),
            plan_id,
            target_parent_path: PathBuf::from(parent_path),
            target_parent_identity,
            target_child_name: child_name,
            target_root_path: PathBuf::from(root_path),
            target_root_identity,
            protected_roots,
            items,
        })
    }

    pub fn copy_export_job_state(&self, job_id: &str) -> AppResult<Option<String>> {
        let connection = self.open()?;
        connection
            .query_row(
                "SELECT state FROM copy_export_jobs WHERE id=?1",
                [job_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(AppError::from)
    }

    /// Queue a previously interrupted/partial copy only after every ambiguous
    /// item has been reconciled and any prepared output-root intent is known
    /// to have completed. This method never replays an ambiguous filesystem
    /// action from SQLite alone.
    pub fn queue_copy_export_resume(&self, job_id: &str) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let state: Option<String> = transaction
            .query_row(
                "SELECT state FROM copy_export_jobs WHERE id=?1",
                [job_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(state) = state else {
            return Err(AppError::NotFound(format!("copy export job {job_id}")));
        };
        if !matches!(
            state.as_str(),
            "partial" | "interrupted" | "cancelled" | "failed" | "reconcile_required"
        ) {
            return Err(AppError::InvalidArgument(
                "copy job is not eligible for resume".into(),
            ));
        }
        let unresolved_items: i64 = transaction.query_row(
            "SELECT COUNT(*) FROM copy_export_job_items
             WHERE job_id=?1 AND state IN
                   ('copying','partial','reconcile_required','rollback_pending','rollback_blocked')",
            [job_id],
            |row| row.get(0),
        )?;
        let ambiguous_root: bool = transaction.query_row(
            "SELECT EXISTS(
                 SELECT 1 FROM file_operation_log
                 WHERE job_id=?1 AND operation_kind='create_output_root'
                   AND state='prepared'
             ) AND EXISTS(
                 SELECT 1 FROM copy_export_jobs WHERE id=?1
                   AND target_root_identity_json IS NULL
             )",
            [job_id],
            |row| row.get(0),
        )?;
        if unresolved_items != 0 || ambiguous_root {
            return Err(AppError::InvalidArgument(
                "copy job has an unresolved filesystem intent; reconcile it before resuming".into(),
            ));
        }
        let timestamp = now();
        transaction.execute(
            "UPDATE copy_export_job_items SET state='pending', error=NULL, updated_at=?2
             WHERE job_id=?1 AND state IN ('failed','cancelled')
               AND partial_file_identity_json IS NULL",
            params![job_id, timestamp],
        )?;
        let changed = transaction.execute(
            "UPDATE copy_export_jobs SET state='queued', cancel_requested=0,
                    completed_at=NULL, updated_at=?2
             WHERE id=?1 AND state IN ('partial','interrupted','cancelled')",
            params![job_id, timestamp],
        )?;
        if changed != 1 {
            return Err(AppError::InvalidArgument(
                "copy job changed before resume could be queued".into(),
            ));
        }
        transaction.execute(
            "INSERT INTO file_operation_log(
                id, job_id, operation_kind, state, intent_json, created_at
             ) VALUES(?1, ?2, 'resume_copy_job', 'prepared', ?3, ?4)",
            params![
                uuid::Uuid::new_v4().to_string(),
                job_id,
                serde_json::to_string(&serde_json::json!({"jobId":job_id}))?,
                timestamp
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Persist a user-confirmed reconciliation decision. Verified adoption is
    /// accepted only when the target has the exact frozen source size/hash.
    pub fn reconcile_copy_export_item(
        &self,
        job_id: &str,
        ordinal: u32,
        decision: &str,
        verified_output: Option<&CommittedTargetIdentity>,
    ) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let frozen: Option<(String, i64, String, String)> = transaction
            .query_row(
                "SELECT i.state, p.source_size, p.source_fingerprint_blake3,
                        p.target_path
                 FROM copy_export_job_items i
                 JOIN copy_export_jobs j ON j.id=i.job_id
                 JOIN organization_plan_items_v2 p ON p.plan_id=j.plan_id
                      AND p.ordinal=i.item_ordinal
                 WHERE i.job_id=?1 AND i.item_ordinal=?2",
                params![job_id, ordinal],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        let Some((item_state, source_size, source_hash, target_path)) = frozen else {
            return Err(AppError::NotFound(format!(
                "copy export item {job_id}:{ordinal}"
            )));
        };
        let timestamp = now();
        match decision {
            "retry_when_target_absent" => {
                if verified_output.is_some()
                    || !matches!(
                        item_state.as_str(),
                        "copying" | "partial" | "reconcile_required" | "failed" | "cancelled"
                    )
                {
                    return Err(AppError::InvalidArgument(
                        "item cannot be retried from its current state".into(),
                    ));
                }
                transaction.execute(
                    "UPDATE copy_export_job_items SET state='pending',
                            partial_file_identity_json=NULL, output_file_identity_json=NULL,
                            output_fingerprint_blake3=NULL, output_size=NULL,
                            error=NULL, updated_at=?3
                     WHERE job_id=?1 AND item_ordinal=?2",
                    params![job_id, ordinal, timestamp],
                )?;
            }
            "adopt_verified_complete" => {
                let output = verified_output.ok_or_else(|| {
                    AppError::InvalidArgument("verified output identity is required".into())
                })?;
                if !matches!(
                    item_state.as_str(),
                    "copying" | "partial" | "reconcile_required" | "failed"
                ) || i64::try_from(output.size_bytes).unwrap_or(i64::MAX) != source_size
                    || output.blake3 != source_hash
                    || identity_key(&output.final_path) != identity_key(Path::new(&target_path))
                {
                    return Err(AppError::InvalidArgument(
                        "verified output does not match the frozen copy item".into(),
                    ));
                }
                transaction.execute(
                    "UPDATE copy_export_job_items SET state='copied',
                            partial_file_identity_json=NULL,
                            output_file_identity_json=?3, output_fingerprint_blake3=?4,
                            output_size=?5, error=NULL, updated_at=?6
                     WHERE job_id=?1 AND item_ordinal=?2",
                    params![
                        job_id,
                        ordinal,
                        serde_json::to_string(output)?,
                        output.blake3,
                        output.size_bytes,
                        timestamp
                    ],
                )?;
            }
            "keep_quarantined" => {
                if verified_output.is_some()
                    || !matches!(
                        item_state.as_str(),
                        "copying" | "partial" | "reconcile_required" | "failed"
                    )
                {
                    return Err(AppError::InvalidArgument(
                        "item cannot be quarantined from its current state".into(),
                    ));
                }
                transaction.execute(
                    "UPDATE copy_export_job_items SET state='reconcile_required',
                            error='quarantined for manual review', updated_at=?3
                     WHERE job_id=?1 AND item_ordinal=?2",
                    params![job_id, ordinal, timestamp],
                )?;
            }
            other => {
                return Err(AppError::InvalidArgument(format!(
                    "unknown copy reconciliation decision: {other}"
                )));
            }
        }
        let item_result = match decision {
            "adopt_verified_complete" => serde_json::json!({
                "decision":decision,
                "verifiedOutput":verified_output,
            }),
            _ => serde_json::json!({"decision":decision}),
        };
        transaction.execute(
            "INSERT INTO file_operation_log(
                id, job_id, item_ordinal, operation_kind, state,
                intent_json, result_json, created_at, completed_at
             ) VALUES(?1, ?2, ?3, 'reconcile_copy_item', 'completed', ?4, ?5, ?6, ?6)",
            params![
                uuid::Uuid::new_v4().to_string(),
                job_id,
                ordinal,
                serde_json::to_string(&serde_json::json!({"decision":decision}))?,
                serde_json::to_string(&item_result)?,
                timestamp
            ],
        )?;
        let unresolved: i64 = transaction.query_row(
            "SELECT COUNT(*) FROM copy_export_job_items
             WHERE job_id=?1 AND state IN ('copying','partial','reconcile_required',
                                            'rollback_pending','rollback_blocked')",
            [job_id],
            |row| row.get(0),
        )?;
        transaction.execute(
            "UPDATE copy_export_jobs SET state=?2, updated_at=?3 WHERE id=?1
             AND state NOT IN ('completed','rolled_back')",
            params![
                job_id,
                if unresolved == 0 {
                    "partial"
                } else {
                    "reconcile_required"
                },
                timestamp
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Close a worker error without discarding target identities. Prepared
    /// filesystem intents and partial item records remain available for
    /// explicit reconciliation after restart.
    pub fn mark_copy_export_job_interrupted(&self, job_id: &str, error: &str) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let exists: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM copy_export_jobs WHERE id=?1)",
            [job_id],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(AppError::NotFound(format!("copy export job {job_id}")));
        }
        let ambiguous: bool = transaction.query_row(
            "SELECT EXISTS(
                 SELECT 1 FROM file_operation_log
                 WHERE job_id=?1 AND state='prepared'
                   AND operation_kind IN ('create_output_root','copy_file','rollback_file')
             ) OR EXISTS(
                 SELECT 1 FROM copy_export_job_items
                 WHERE job_id=?1 AND state IN
                       ('copying','partial','reconcile_required','rollback_pending')
             )",
            [job_id],
            |row| row.get(0),
        )?;
        let timestamp = now();
        transaction.execute(
            "UPDATE copy_export_jobs SET state=?2, updated_at=?3, cancel_requested=0
             WHERE id=?1 AND state IN ('queued','running','cancelling','rolling_back')",
            params![
                job_id,
                if ambiguous {
                    "reconcile_required"
                } else {
                    "interrupted"
                },
                timestamp
            ],
        )?;
        transaction.execute(
            "INSERT INTO file_operation_log(
                id, job_id, operation_kind, state, intent_json, result_json,
                created_at, completed_at
             ) VALUES(?1, ?2, 'runner_interrupted', 'partial', ?3, ?4, ?5, ?5)",
            params![
                uuid::Uuid::new_v4().to_string(),
                job_id,
                serde_json::to_string(&serde_json::json!({"jobId":job_id}))?,
                serde_json::to_string(&serde_json::json!({"error":error}))?,
                timestamp
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Revalidate the live catalog membership and the cheap, handle-bound
    /// source metadata captured by an immutable plan. Full source bytes are
    /// verified by the runner immediately before copying.
    pub fn validate_copy_export_plan_fresh(&self, plan_id: &str) -> AppResult<()> {
        struct FrozenItem {
            asset_id: i64,
            library_id: i64,
            source_root_path: PathBuf,
            source_path: PathBuf,
            source_relative_path: String,
            source_fingerprint: String,
            source_size: u64,
            source_modified_at: i64,
            source_modified_filetime: u64,
            capture_time: Option<String>,
            classification_revision: i64,
            source_file_identity: Option<DurableFileIdentity>,
        }

        let (frozen_items, fresh) = {
            let mut connection = self.open()?;
            let transaction = connection.transaction()?;
            let header: Option<(String, String)> = transaction
                .query_row(
                    "SELECT scope_json, status FROM organization_plans_v2 WHERE id=?1",
                    [plan_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let Some((scope_json, status)) = header else {
                return Err(AppError::NotFound(format!("organization plan {plan_id}")));
            };
            if !matches!(status.as_str(), "ready" | "consumed") {
                return Err(AppError::InvalidArgument(
                    "organization plan is no longer valid for authorization".into(),
                ));
            }
            let scope: OrganizationPlanScopeV2 = serde_json::from_str(&scope_json)?;
            let mut statement = transaction.prepare(
                "SELECT asset_id, library_id, source_root_path, source_path,
                        source_relative_path, source_fingerprint_blake3, source_size,
                        source_modified_at, source_modified_filetime, capture_time,
                        classification_revision, source_file_identity_json
                 FROM organization_plan_items_v2 WHERE plan_id=?1 ORDER BY ordinal",
            )?;
            let raw = statement
                .query_map([plan_id], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, i64>(6)?,
                        row.get::<_, i64>(7)?,
                        row.get::<_, i64>(8)?,
                        row.get::<_, Option<String>>(9)?,
                        row.get::<_, i64>(10)?,
                        row.get::<_, String>(11)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            drop(statement);
            let frozen_items = raw
                .into_iter()
                .map(
                    |(
                        asset_id,
                        library_id,
                        source_root_path,
                        source_path,
                        source_relative_path,
                        source_fingerprint,
                        source_size,
                        source_modified_at,
                        source_modified_filetime,
                        capture_time,
                        classification_revision,
                        source_file_identity_json,
                    )| {
                        Ok(FrozenItem {
                            asset_id,
                            library_id,
                            source_root_path: PathBuf::from(source_root_path),
                            source_path: PathBuf::from(source_path),
                            source_relative_path,
                            source_fingerprint,
                            source_size: u64::try_from(source_size).map_err(|_| {
                                AppError::InvalidArgument("negative frozen source size".into())
                            })?,
                            source_modified_at,
                            source_modified_filetime: u64::try_from(source_modified_filetime)
                                .map_err(|_| {
                                    AppError::InvalidArgument(
                                        "negative frozen source FILETIME".into(),
                                    )
                                })?,
                            capture_time,
                            classification_revision,
                            source_file_identity: serde_json::from_str(&source_file_identity_json)?,
                        })
                    },
                )
                .collect::<AppResult<Vec<_>>>()?;
            let current = Self::snapshot_organization_scope_v2_on(&transaction, &scope)?;
            let has_missing_explicit = !current.missing_explicit_asset_ids.is_empty();
            let current_by_id = current
                .assets
                .into_iter()
                .map(|item| (item.asset.id, item))
                .collect::<HashMap<_, _>>();
            let mut fresh = !has_missing_explicit && current_by_id.len() == frozen_items.len();
            if fresh {
                for frozen in &frozen_items {
                    let Some(live) = current_by_id.get(&frozen.asset_id) else {
                        fresh = false;
                        break;
                    };
                    let live_relative = crate::copy_export_plan::normalize_owner_relative(
                        &live.asset.relative_path,
                    );
                    let frozen_relative = crate::copy_export_plan::normalize_owner_relative(
                        &frozen.source_relative_path,
                    );
                    if live.asset.library_id != frozen.library_id
                        || identity_key(Path::new(&live.asset.absolute_path))
                            != identity_key(&frozen.source_path)
                        || identity_key(&live.source_root_path)
                            != identity_key(&frozen.source_root_path)
                        || live_relative.is_none()
                        || live_relative != frozen_relative
                        || live.fingerprint_blake3 != frozen.source_fingerprint
                        || live.asset.file_size.max(0) as u64 != frozen.source_size
                        || live.asset.modified_at != frozen.source_modified_at
                        || live.asset.capture_time != frozen.capture_time
                        || live.classification_revision != frozen.classification_revision
                        || live.asset.file_status != "present"
                        || live.asset.scan_status == "failed"
                    {
                        fresh = false;
                        break;
                    }
                }
            }
            transaction.commit()?;
            (frozen_items, fresh)
        };
        if !fresh {
            self.mark_copy_plan_stale(plan_id)?;
            return Err(AppError::InvalidArgument(
                "organization plan is stale; recreate the preview before copying".into(),
            ));
        }

        let files = FileOperationService;
        for item in frozen_items {
            let metadata = match files.inspect_source_metadata(&item.source_path) {
                Ok(metadata) => metadata,
                Err(_) => {
                    self.mark_copy_plan_stale(plan_id)?;
                    return Err(AppError::InvalidArgument(
                        "organization plan source is no longer available; recreate the preview"
                            .into(),
                    ));
                }
            };
            if metadata.identity != item.source_file_identity
                || metadata.size_bytes != item.source_size
                || metadata.modified_time != item.source_modified_filetime
            {
                self.mark_copy_plan_stale(plan_id)?;
                return Err(AppError::InvalidArgument(
                    "organization plan source changed; recreate the preview before copying".into(),
                ));
            }
        }
        Ok(())
    }

    fn mark_copy_plan_stale(&self, plan_id: &str) -> AppResult<()> {
        let connection = self.open()?;
        let summary_json: Option<String> = connection
            .query_row(
                "SELECT summary_json FROM organization_plans_v2 WHERE id=?1",
                [plan_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(summary_json) = summary_json else {
            return Ok(());
        };
        let mut summary: OrganizationPlanSummaryV2 = serde_json::from_str(&summary_json)?;
        summary.status = CopyPlanStatus::Stale;
        connection.execute(
            "UPDATE organization_plans_v2 SET status='stale', summary_json=?2, updated_at=?3
             WHERE id=?1 AND status IN ('ready','consumed')",
            params![plan_id, serde_json::to_string(&summary)?, now()],
        )?;
        Ok(())
    }

    pub fn copy_export_job_page(
        &self,
        job_id: &str,
        item_page: u32,
        item_page_size: u32,
    ) -> AppResult<Option<CopyExportJobPage>> {
        let connection = self.open()?;
        let head: Option<CopyExportJobPageHead> = connection
            .query_row(
                "SELECT j.id, j.plan_id, j.target_root_path, j.state, j.progress_completed_items,
                        j.progress_total_items, j.progress_completed_bytes,
                        j.progress_total_bytes, j.current_item_ordinal,
                        j.cancel_requested, j.created_at, j.updated_at,
                        (SELECT COUNT(*) FROM copy_export_job_items i WHERE i.job_id=j.id)
                 FROM copy_export_jobs j WHERE j.id=?1",
                [job_id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                        row.get(7)?,
                        row.get(8)?,
                        row.get(9)?,
                        row.get(10)?,
                        row.get(11)?,
                        row.get(12)?,
                    ))
                },
            )
            .optional()?;
        let Some((
            id,
            plan_id,
            target_root,
            state,
            completed_items,
            total_items,
            completed_bytes,
            total_bytes,
            current_ordinal,
            cancel_requested,
            created_at,
            updated_at,
            item_total,
        )) = head
        else {
            return Ok(None);
        };
        let item_page = item_page.max(1);
        let item_page_size = item_page_size.clamp(1, 100);
        let offset = i64::from(item_page.saturating_sub(1)) * i64::from(item_page_size);
        let mut statement = connection.prepare(
            "SELECT i.item_ordinal, i.asset_id, i.state, i.attempts,
                    p.target_relative_path, p.source_file_identity_json,
                    p.source_fingerprint_blake3, p.source_size, p.source_modified_filetime,
                    i.partial_file_identity_json, i.output_file_identity_json
             FROM copy_export_job_items i
             JOIN organization_plan_items_v2 p
               ON p.plan_id=(SELECT plan_id FROM copy_export_jobs WHERE id=i.job_id)
              AND p.ordinal=i.item_ordinal
             WHERE i.job_id=?1 ORDER BY i.item_ordinal LIMIT ?2 OFFSET ?3",
        )?;
        let rows = statement
            .query_map(params![job_id, item_page_size, offset], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, Option<String>>(9)?,
                    row.get::<_, Option<String>>(10)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut items = Vec::with_capacity(rows.len());
        for (
            ordinal,
            asset_id,
            item_state,
            attempts,
            target_relative_path,
            source_identity_json,
            source_hash,
            source_size,
            source_modified,
            partial_json,
            output_json,
        ) in rows
        {
            let identity: Option<DurableFileIdentity> =
                serde_json::from_str(&source_identity_json)?;
            let partial_snapshot: Option<OperationFileSnapshot> = partial_json
                .as_deref()
                .and_then(|json| serde_json::from_str::<serde_json::Value>(json).ok())
                .filter(|value| value.get("blake3").is_some())
                .map(serde_json::from_value)
                .transpose()?;
            let partial_target_identity = if let Some(snapshot) = &partial_snapshot {
                snapshot.identity.clone()
            } else {
                partial_json
                    .as_deref()
                    .map(serde_json::from_str::<DurableFileIdentity>)
                    .transpose()?
            };
            items.push(CopyExportJobPageItem {
                ordinal: u32::try_from(ordinal).map_err(|_| {
                    AppError::InvalidArgument("copy item ordinal is out of range".into())
                })?,
                asset_id,
                state: item_state,
                attempts: u32::try_from(attempts).unwrap_or_default(),
                target_relative_path: PathBuf::from(target_relative_path),
                source_snapshot: OperationFileSnapshot {
                    identity,
                    size_bytes: u64::try_from(source_size).unwrap_or_default(),
                    modified_time: u64::try_from(source_modified).unwrap_or_default(),
                    blake3: source_hash,
                },
                partial_target_identity,
                partial_snapshot,
                output_identity: output_json
                    .map(|json| serde_json::from_str(&json))
                    .transpose()?,
            });
        }
        Ok(Some(CopyExportJobPage {
            job_id: id,
            plan_id,
            target_root,
            state,
            progress_completed_items: u64::try_from(completed_items).unwrap_or_default(),
            progress_total_items: u64::try_from(total_items).unwrap_or_default(),
            progress_completed_bytes: u64::try_from(completed_bytes).unwrap_or_default(),
            progress_total_bytes: u64::try_from(total_bytes).unwrap_or_default(),
            current_item_ordinal: current_ordinal.and_then(|value| u32::try_from(value).ok()),
            cancel_requested: cancel_requested != 0,
            created_at,
            updated_at,
            item_total: u64::try_from(item_total).unwrap_or_default(),
            item_page,
            item_page_size,
            items,
        }))
    }

    pub fn list_recent_copy_export_jobs(
        &self,
        limit: u32,
    ) -> AppResult<Vec<RecentCopyExportJobRecord>> {
        let connection = self.open()?;
        let mut statement = connection.prepare(
            "SELECT id, plan_id, target_root_path, state, progress_completed_items,
                    progress_total_items, created_at, updated_at
             FROM copy_export_jobs ORDER BY created_at DESC, id DESC LIMIT ?1",
        )?;
        statement
            .query_map([limit.clamp(1, 100)], |row| {
                Ok(RecentCopyExportJobRecord {
                    job_id: row.get(0)?,
                    plan_id: row.get(1)?,
                    target_root: row.get(2)?,
                    state: row.get(3)?,
                    progress_completed_items: u64::try_from(row.get::<_, i64>(4)?)
                        .unwrap_or_default(),
                    progress_total_items: u64::try_from(row.get::<_, i64>(5)?).unwrap_or_default(),
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()
            .map_err(AppError::from)
    }

    pub fn record_copy_export_root_created(
        &self,
        job_id: &str,
        identity: &DurableFileIdentity,
    ) -> AppResult<()> {
        let json = serde_json::to_string(identity)?;
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let plan_id: String = transaction.query_row(
            "SELECT plan_id FROM copy_export_jobs WHERE id=?1",
            [job_id],
            |row| row.get(0),
        )?;
        let changed = transaction.execute(
            "UPDATE copy_export_jobs SET target_root_identity_json=?2,
                    updated_at=?3 WHERE id=?1 AND target_root_identity_json IS NULL",
            params![job_id, json, now()],
        )?;
        if changed != 1 {
            return Err(AppError::InvalidArgument(
                "copy job target root identity was already recorded".into(),
            ));
        }
        transaction.execute(
            "UPDATE organization_plans_v2 SET target_root_state='created',
                    target_root_identity_json=?2, updated_at=?3 WHERE id=?1",
            params![plan_id, json, now()],
        )?;
        transaction.execute(
            "UPDATE file_operation_log SET state='completed', result_json=?2,
                    completed_at=?3
             WHERE id=(SELECT id FROM file_operation_log
                       WHERE job_id=?1 AND operation_kind='create_output_root'
                       ORDER BY created_at DESC, id DESC LIMIT 1)",
            params![job_id, json, now()],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn mark_copy_export_root_create_failed(&self, job_id: &str, error: &str) -> AppResult<()> {
        let connection = self.open()?;
        connection.execute(
            "UPDATE file_operation_log SET state='failed', result_json=?2,
                    completed_at=?3
             WHERE id=(SELECT id FROM file_operation_log
                       WHERE job_id=?1 AND operation_kind='create_output_root'
                         AND state='prepared'
                       ORDER BY created_at DESC, id DESC LIMIT 1)",
            params![
                job_id,
                serde_json::to_string(&serde_json::json!({"error":error}))?,
                now()
            ],
        )?;
        Ok(())
    }

    pub fn mark_copy_export_item_started(&self, job_id: &str, ordinal: u32) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let item: Option<(i64, String, String, String, String, String)> = transaction
            .query_row(
                "SELECT i.asset_id, i.source_path, i.source_fingerprint_blake3,
                        i.target_path, i.state, p.target_relative_path
                 FROM copy_export_job_items i
                 JOIN copy_export_jobs j ON j.id=i.job_id
                 JOIN organization_plan_items_v2 p ON p.plan_id=j.plan_id
                    AND p.ordinal=i.item_ordinal
                 WHERE i.job_id=?1 AND i.item_ordinal=?2",
                params![job_id, ordinal],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )
            .optional()?;
        let Some((asset_id, source_path, source_hash, target_path, state, target_relative)) = item
        else {
            return Err(AppError::NotFound(format!("copy item {job_id}/{ordinal}")));
        };
        if state != "pending" && state != "failed" && state != "cancelled" {
            return Err(AppError::InvalidArgument(format!(
                "copy item cannot start from {state}"
            )));
        }
        let timestamp = now();
        let intent = serde_json::to_string(&serde_json::json!({
            "assetId": asset_id,
            "sourcePath": source_path,
            "sourceBlake3": source_hash,
            "targetPath": target_path,
            "targetRelativePath": target_relative,
            "createdParentDirectories": Path::new(&target_relative)
                .parent()
                .map(|parent| parent.to_string_lossy().into_owned())
                .filter(|parent| !parent.is_empty()),
        }))?;
        transaction.execute(
            "INSERT INTO file_operation_log(
                id, job_id, item_ordinal, operation_kind, state,
                intent_json, created_at
             ) VALUES(?1, ?2, ?3, 'copy_file', 'prepared', ?4, ?5)",
            params![
                uuid::Uuid::new_v4().to_string(),
                job_id,
                ordinal,
                intent,
                timestamp
            ],
        )?;
        transaction.execute(
            "UPDATE copy_export_job_items SET state='copying', attempts=attempts+1,
                    error=NULL, updated_at=?3 WHERE job_id=?1 AND item_ordinal=?2",
            params![job_id, ordinal, timestamp],
        )?;
        transaction.execute(
            "UPDATE copy_export_jobs SET state='running', current_item_ordinal=?2,
                    updated_at=?3 WHERE id=?1 AND state IN ('queued','running')",
            params![job_id, ordinal, timestamp],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn record_copy_export_item_target_created(
        &self,
        job_id: &str,
        ordinal: u32,
        identity: &DurableFileIdentity,
    ) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let changed = transaction.execute(
            "UPDATE copy_export_job_items SET partial_file_identity_json=?3,
                    updated_at=?4 WHERE job_id=?1 AND item_ordinal=?2 AND state='copying'",
            params![job_id, ordinal, serde_json::to_string(identity)?, now()],
        )?;
        if changed != 1 {
            return Err(AppError::InvalidArgument(
                "copy target identity could not be journaled".into(),
            ));
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn mark_copy_export_item_copied(
        &self,
        job_id: &str,
        ordinal: u32,
        output: &CommittedTargetIdentity,
    ) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let timestamp = now();
        let changed = transaction.execute(
            "UPDATE copy_export_job_items SET state='copied',
                    output_file_identity_json=?3, output_fingerprint_blake3=?4,
                    output_size=?5, partial_file_identity_json=NULL,
                    updated_at=?6
             WHERE job_id=?1 AND item_ordinal=?2 AND state='copying'",
            params![
                job_id,
                ordinal,
                serde_json::to_string(output)?,
                output.blake3,
                i64::try_from(output.size_bytes).unwrap_or(i64::MAX),
                timestamp
            ],
        )?;
        if changed != 1 {
            return Err(AppError::InvalidArgument(
                "completed copy item is no longer in copying state".into(),
            ));
        }
        transaction.execute(
            "UPDATE file_operation_log SET state='completed', result_json=?3,
                    completed_at=?4
             WHERE id=(SELECT id FROM file_operation_log
                       WHERE job_id=?1 AND item_ordinal=?2 AND operation_kind='copy_file'
                       ORDER BY created_at DESC, id DESC LIMIT 1)",
            params![job_id, ordinal, serde_json::to_string(output)?, timestamp],
        )?;
        transaction.execute(
            "UPDATE copy_export_jobs SET progress_completed_items=(
                        SELECT COUNT(*) FROM copy_export_job_items
                        WHERE job_id=?1 AND state='copied'),
                    progress_completed_bytes=(
                        SELECT COALESCE(SUM(output_size),0) FROM copy_export_job_items
                        WHERE job_id=?1 AND state='copied'), updated_at=?2
             WHERE id=?1",
            params![job_id, timestamp],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn mark_copy_export_item_failed(
        &self,
        job_id: &str,
        ordinal: u32,
        error: &str,
        partial: Option<&OperationFileSnapshot>,
    ) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let previous_target_identity: Option<String> = transaction
            .query_row(
                "SELECT partial_file_identity_json FROM copy_export_job_items
                 WHERE job_id=?1 AND item_ordinal=?2",
                params![job_id, ordinal],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        let timestamp = now();
        let state = if partial.is_some() {
            "partial"
        } else if previous_target_identity.is_some() {
            "reconcile_required"
        } else {
            "failed"
        };
        transaction.execute(
            "UPDATE copy_export_job_items SET state=?3, error=?4,
                    partial_file_identity_json=COALESCE(?5, partial_file_identity_json),
                    updated_at=?6
             WHERE job_id=?1 AND item_ordinal=?2 AND state IN ('copying','pending')",
            params![
                job_id,
                ordinal,
                state,
                error,
                partial.map(serde_json::to_string).transpose()?,
                timestamp
            ],
        )?;
        transaction.execute(
            "UPDATE file_operation_log SET state=?3,
                    result_json=?4, completed_at=?5
             WHERE id=(SELECT id FROM file_operation_log
                       WHERE job_id=?1 AND item_ordinal=?2 AND operation_kind='copy_file'
                       ORDER BY created_at DESC, id DESC LIMIT 1)",
            params![
                job_id,
                ordinal,
                if state == "failed" {
                    "failed"
                } else {
                    "partial"
                },
                serde_json::to_string(&serde_json::json!({"error":error,"partial":partial}))?,
                timestamp
            ],
        )?;
        transaction.execute(
            "UPDATE copy_export_jobs SET state=?2, updated_at=?3 WHERE id=?1",
            params![
                job_id,
                if state == "reconcile_required" {
                    "reconcile_required"
                } else {
                    "partial"
                },
                timestamp
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Record a failed item after the runner has proved that its exact
    /// create-new target was removed through the still-held writer handle.
    /// This is the only failure path allowed to clear a journaled target ID.
    pub fn mark_copy_export_item_aborted_failed(
        &self,
        job_id: &str,
        ordinal: u32,
        error: &str,
    ) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let timestamp = now();
        let changed = transaction.execute(
            "UPDATE copy_export_job_items SET state='failed', error=?3,
                    partial_file_identity_json=NULL, updated_at=?4
             WHERE job_id=?1 AND item_ordinal=?2 AND state='copying'",
            params![job_id, ordinal, error, timestamp],
        )?;
        if changed != 1 {
            return Err(AppError::InvalidArgument(
                "aborted copy item is no longer in copying state".into(),
            ));
        }
        transaction.execute(
            "UPDATE file_operation_log SET state='failed', result_json=?3,
                    completed_at=?4
             WHERE id=(SELECT id FROM file_operation_log
                       WHERE job_id=?1 AND item_ordinal=?2 AND operation_kind='copy_file'
                       ORDER BY created_at DESC, id DESC LIMIT 1)",
            params![
                job_id,
                ordinal,
                serde_json::to_string(&serde_json::json!({"error":error,"targetAborted":true}))?,
                timestamp
            ],
        )?;
        transaction.execute(
            "UPDATE copy_export_jobs SET state='partial', updated_at=?2 WHERE id=?1",
            params![job_id, timestamp],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn mark_copy_export_item_cancelled(&self, job_id: &str, ordinal: u32) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let timestamp = now();
        transaction.execute(
            "UPDATE copy_export_job_items SET state='cancelled',
                    partial_file_identity_json=NULL, error='cancelled', updated_at=?3
             WHERE job_id=?1 AND item_ordinal=?2 AND state='copying'",
            params![job_id, ordinal, timestamp],
        )?;
        transaction.execute(
            "UPDATE file_operation_log SET state='failed',
                    result_json=?3, completed_at=?4
             WHERE id=(SELECT id FROM file_operation_log WHERE job_id=?1 AND item_ordinal=?2
                       AND operation_kind='copy_file' ORDER BY created_at DESC, id DESC LIMIT 1)",
            params![job_id, ordinal, "{\"cancelled\":true}", timestamp],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn request_cancel_copy_export(&self, job_id: &str) -> AppResult<()> {
        let connection = self.open()?;
        let changed = connection.execute(
            "UPDATE copy_export_jobs SET cancel_requested=1,
                    state=CASE WHEN state IN ('queued','running') THEN 'cancelling' ELSE state END,
                    updated_at=?2 WHERE id=?1 AND state IN ('queued','running','cancelling')",
            params![job_id, now()],
        )?;
        if changed == 0 {
            return Err(AppError::InvalidArgument(
                "copy job cannot be cancelled in its current state".into(),
            ));
        }
        Ok(())
    }

    pub fn is_copy_export_cancel_requested(&self, job_id: &str) -> AppResult<bool> {
        let connection = self.open()?;
        connection
            .query_row(
                "SELECT cancel_requested != 0 FROM copy_export_jobs WHERE id=?1",
                [job_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("copy export job {job_id}")))
    }

    pub fn finish_copy_export_job(&self, job_id: &str) -> AppResult<()> {
        let connection = self.open()?;
        let (cancelled, total, terminal, problematic): (bool, i64, i64, i64) = connection
            .query_row(
                "SELECT j.cancel_requested != 0,
                    COUNT(*),
                    COALESCE(SUM(CASE WHEN i.state IN ('copied','skipped') THEN 1 ELSE 0 END),0),
                    COALESCE(SUM(CASE WHEN i.state IN ('failed','partial','reconcile_required')
                                      THEN 1 ELSE 0 END),0)
             FROM copy_export_jobs j JOIN copy_export_job_items i ON i.job_id=j.id
             WHERE j.id=?1",
                [job_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )?;
        if total == 0 {
            return Err(AppError::InvalidArgument(
                "copy job has no journaled items".into(),
            ));
        }
        let state = if total == terminal {
            "completed"
        } else if problematic > 0 {
            "partial"
        } else if cancelled {
            "cancelled"
        } else {
            "partial"
        };
        connection.execute(
            "UPDATE copy_export_jobs SET state=?2, completed_at=?3, updated_at=?3
             WHERE id=?1 AND state IN ('running','cancelling','queued','partial')",
            params![job_id, state, now()],
        )?;
        Ok(())
    }

    pub fn begin_copy_export_rollback(&self, job_id: &str) -> AppResult<()> {
        let connection = self.open()?;
        let changed = connection.execute(
            "UPDATE copy_export_jobs SET state='rolling_back', updated_at=?2
             WHERE id=?1 AND state IN ('completed','partial','interrupted','reconcile_required')",
            params![job_id, now()],
        )?;
        if changed != 1 {
            return Err(AppError::InvalidArgument(
                "copy job is not eligible for rollback".into(),
            ));
        }
        Ok(())
    }

    pub fn mark_copy_export_rollback_item(
        &self,
        job_id: &str,
        ordinal: u32,
        deleted: bool,
        error: Option<&str>,
    ) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let timestamp = now();
        let state = if deleted {
            "rolled_back"
        } else {
            "rollback_blocked"
        };
        transaction.execute(
            "UPDATE copy_export_job_items SET state=?3, error=?4, updated_at=?5
             WHERE job_id=?1 AND item_ordinal=?2 AND state IN ('copied','rollback_pending','rollback_blocked')",
            params![job_id, ordinal, state, error, timestamp],
        )?;
        transaction.execute(
            "INSERT INTO file_operation_log(
                id, job_id, item_ordinal, operation_kind, state,
                intent_json, result_json, created_at, completed_at
             ) VALUES(?1, ?2, ?3, 'rollback_file', ?4, ?5, ?6, ?7, ?7)",
            params![
                uuid::Uuid::new_v4().to_string(),
                job_id,
                ordinal,
                if deleted { "completed" } else { "blocked" },
                serde_json::to_string(&serde_json::json!({"ordinal":ordinal}))?,
                serde_json::to_string(&serde_json::json!({"deleted":deleted,"error":error}))?,
                timestamp
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Persist rollback intent before the runner attempts its same-handle
    /// delete. A crash leaves the item in rollback_pending for reconciliation.
    pub fn mark_copy_export_rollback_item_started(
        &self,
        job_id: &str,
        ordinal: u32,
    ) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let item: Option<(String, Option<String>, Option<String>)> = transaction
            .query_row(
                "SELECT target_path, output_file_identity_json, output_fingerprint_blake3
                 FROM copy_export_job_items
                 WHERE job_id=?1 AND item_ordinal=?2 AND state='copied'",
                params![job_id, ordinal],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let Some((target_path, identity_json, fingerprint)) = item else {
            return Err(AppError::InvalidArgument(
                "only a copied item can enter rollback".into(),
            ));
        };
        let changed = transaction.execute(
            "UPDATE copy_export_job_items SET state='rollback_pending', updated_at=?3
             WHERE job_id=?1 AND item_ordinal=?2 AND state='copied'",
            params![job_id, ordinal, now()],
        )?;
        if changed != 1 {
            return Err(AppError::InvalidArgument(
                "rollback item state changed before intent was recorded".into(),
            ));
        }
        let intent = serde_json::to_string(&serde_json::json!({
            "targetPath":target_path,
            "targetIdentity":identity_json,
            "targetBlake3":fingerprint,
        }))?;
        transaction.execute(
            "INSERT INTO file_operation_log(
                id, job_id, item_ordinal, operation_kind, state,
                intent_json, created_at
             ) VALUES(?1, ?2, ?3, 'rollback_file', 'prepared', ?4, ?5)",
            params![
                uuid::Uuid::new_v4().to_string(),
                job_id,
                ordinal,
                intent,
                now()
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn finish_copy_export_rollback(&self, job_id: &str) -> AppResult<()> {
        let connection = self.open()?;
        let remaining: i64 = connection.query_row(
            "SELECT COUNT(*) FROM copy_export_job_items
             WHERE job_id=?1 AND state IN ('copied','rollback_pending','rollback_blocked')",
            [job_id],
            |row| row.get(0),
        )?;
        connection.execute(
            "UPDATE copy_export_jobs SET state=?2, completed_at=?3, updated_at=?3
             WHERE id=?1 AND state='rolling_back'",
            params![
                job_id,
                if remaining == 0 {
                    "rolled_back"
                } else {
                    "partial"
                },
                now()
            ],
        )?;
        Ok(())
    }

    /// Current write-protection boundary used for every operation phase.
    /// Missing or unverifiable roots fail closed rather than being silently
    /// omitted from the protected set.
    pub fn current_protected_roots(&self, app_data_path: &Path) -> AppResult<Vec<ProtectedRoot>> {
        let mut roots = self
            .library_source_roots()?
            .into_iter()
            .map(|root| root.source_path)
            .collect::<Vec<_>>();
        roots.push(app_data_path.to_path_buf());
        roots.sort_by_key(|path| crate::source_identity::identity_key(path));
        roots.dedup_by(|left, right| {
            crate::source_identity::identity_key(left)
                == crate::source_identity::identity_key(right)
        });
        roots
            .into_iter()
            .map(|path| ProtectedRoot::from_existing(&path).map_err(AppError::from))
            .collect()
    }

    pub fn existing_asset_lookup_session(&self) -> AppResult<ExistingAssetLookupSession> {
        Ok(ExistingAssetLookupSession {
            connection: self.open()?,
        })
    }

    /// Read one JSON value from the shared preference table.
    pub fn workflow_preference(&self, key: &str) -> AppResult<Option<String>> {
        let connection = self.open()?;
        Ok(connection
            .query_row(
                "SELECT value_json FROM workflow_preferences WHERE key=?1",
                [key],
                |row| row.get::<_, String>(0),
            )
            .optional()?)
    }

    /// Write one JSON value into the shared preference table.
    pub fn set_workflow_preference(&self, key: &str, value_json: &str) -> AppResult<()> {
        let connection = self.open()?;
        connection.execute(
            "INSERT INTO workflow_preferences(key, value_json, updated_at)
             VALUES(?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json,
                                           updated_at=excluded.updated_at",
            params![key, value_json, now()],
        )?;
        Ok(())
    }

    /// First `limit` assets of a scope. Naming previews use it instead of the
    /// full plan snapshot so typing in the builder stays cheap.
    pub(crate) fn sample_organization_scope_v2(
        &self,
        scope: &OrganizationPlanScopeV2,
        limit: u32,
    ) -> AppResult<Vec<AssetListItem>> {
        let limit = limit.clamp(1, 8);
        let connection = self.open()?;
        let mut assets = Vec::new();
        match scope {
            OrganizationPlanScopeV2::Query { query } => {
                validate_asset_query(query)?;
                let page = AssetQuery {
                    page: 1,
                    page_size: limit,
                    ..query.as_ref().clone()
                };
                let result =
                    Self::query_assets_full_with_constraints_on(&connection, &page, None, None)?;
                assets.extend(result.items);
            }
            OrganizationPlanScopeV2::ExplicitAssets { asset_ids } => {
                let mut ids = asset_ids.clone();
                ids.sort_unstable();
                ids.dedup();
                let query = AssetQuery {
                    version: ASSET_QUERY_VERSION,
                    root: AssetQueryRoot::All,
                    include_descendants: false,
                    filter: AssetFilter::default(),
                    sort: AssetSortField::FileName,
                    sort_color: None,
                    direction: SortDirection::Asc,
                    page: 1,
                    page_size: 1,
                };
                for asset_id in ids.into_iter().take(limit as usize) {
                    let result = Self::query_assets_full_with_constraints_on(
                        &connection,
                        &query,
                        None,
                        Some(asset_id),
                    )?;
                    if let Some(asset) = result.items.into_iter().next() {
                        assets.push(asset);
                    }
                }
            }
        }
        Ok(assets)
    }

    pub fn initialize(&self) -> AppResult<()> {
        if let Some(parent) = self.database_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut connection = self.open_unchecked()?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL
            );",
        )?;
        let current: i64 = connection.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?;
        // Take one consistent snapshot of the pre-upgrade catalog. Fresh
        // catalogs have no user state to recover and deliberately skip it.
        let migration_backup = if current > 0 && current < 19 {
            Some(create_verified_catalog_backup(
                &connection,
                &self.database_path,
                current,
                "pre_migration",
            )?)
        } else {
            None
        };
        for (version, sql) in [
            (1_i64, INITIAL_MIGRATION),
            (2_i64, SEMANTIC_MIGRATION),
            (3_i64, ORGANIZATION_MIGRATION),
            (4_i64, LIBRARY_UX_MIGRATION),
            (5_i64, LIBRARY_SOURCE_MIGRATION),
            (6_i64, ASSET_IDENTITY_MIGRATION),
            (7_i64, MANUAL_LIBRARY_HIERARCHY_MIGRATION),
            (8_i64, ASSET_LIBRARY_ASSIGNMENT_MIGRATION),
            (9_i64, MANUAL_CLASSIFICATION_MIGRATION),
            (10_i64, MANUAL_ASSET_MARKS_MIGRATION),
            (11_i64, PHOTO_WORKFLOW_MVP_MIGRATION),
            (12_i64, SEMANTIC_TAXONOMY_MIGRATION),
            (13_i64, PLACES365_EVIDENCE_MIGRATION),
            (14_i64, SUBJECT_ANALYSIS_MIGRATION),
            (15_i64, IMPORT_SUBFOLDER_SCOPE_MIGRATION),
            (16_i64, UNIFIED_SOURCE_COLLECTION_MIGRATION),
            (17_i64, SEMANTIC_ANALYSIS_TAXONOMY_MIGRATION),
            // Version 18 was reserved by an archived, unapplied editor WIP.
            // Keep the gap and rebase that WIP before it can ever be applied.
            (19_i64, CORE_COPY_EXPORT_MIGRATION),
        ] {
            if current < version {
                let transaction = connection.transaction()?;
                transaction.execute_batch(sql)?;
                if version == 16 {
                    migrate_unified_source_collection(&transaction)?;
                }
                transaction.execute(
                    "INSERT INTO schema_migrations(version, applied_at) VALUES(?1, ?2)",
                    params![version, now()],
                )?;
                transaction.commit()?;
            }
        }
        let timestamp = now();
        let has_catalog_identity: bool = connection.query_row(
            "SELECT EXISTS(
                    SELECT 1 FROM catalog_runtime_state WHERE singleton=1
                 )",
            [],
            |row| row.get(0),
        )?;
        if has_catalog_identity {
            connection.execute(
                "UPDATE catalog_runtime_state
                 SET instance_epoch=instance_epoch+1, updated_at=?1
                 WHERE singleton=1",
                [&timestamp],
            )?;
        } else {
            connection.execute(
                "INSERT INTO catalog_runtime_state(
                    singleton, catalog_id, instance_epoch, created_at, updated_at
                 ) VALUES(1, ?1, 1, ?2, ?2)",
                params![uuid::Uuid::new_v4().to_string(), timestamp],
            )?;
        }
        if let Some(backup) = migration_backup {
            connection.execute(
                "INSERT INTO catalog_backup_records(
                    id, backup_path, purpose, schema_version, database_identity,
                    backup_blake3, integrity_check, foreign_key_check_count,
                    restore_check, created_at, verified_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    backup.id,
                    backup.backup_path,
                    backup.purpose,
                    backup.schema_version,
                    backup.database_identity,
                    backup.backup_blake3,
                    backup.integrity_check,
                    backup.foreign_key_check_count,
                    backup.restore_check,
                    backup.created_at,
                    backup.verified_at,
                ],
            )?;
        }
        self.backfill_path_identities()?;
        self.recover_interrupted_jobs_during_initialization()?;
        Ok(())
    }

    fn backfill_path_identities(&self) -> AppResult<()> {
        let mut connection = self.open_unchecked()?;
        let transaction = connection.transaction()?;
        let library_needs_backfill: bool = transaction.query_row(
            "SELECT EXISTS(
                SELECT 1 FROM libraries
                WHERE source_identity_key = '' OR source_path = ''
            )",
            [],
            |row| row.get(0),
        )?;
        let asset_needs_backfill: bool = transaction.query_row(
            "SELECT EXISTS(
                SELECT 1 FROM assets
                WHERE asset_identity_key = ''
            )",
            [],
            |row| row.get(0),
        )?;

        if library_needs_backfill {
            let libraries = {
                let mut statement =
                    transaction.prepare("SELECT id, root_path FROM libraries ORDER BY id")?;
                statement
                    .query_map([], |row| {
                        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
                    })?
                    .collect::<Result<Vec<_>, _>>()?
            };
            for (library_id, root_path) in libraries {
                let source_path =
                    std::fs::canonicalize(&root_path).unwrap_or_else(|_| PathBuf::from(&root_path));
                let source_path_string = source_path.to_string_lossy().into_owned();
                let source_identity_key = identity_key(&source_path);
                let name = library_name(&source_path, &root_path);
                transaction.execute(
                    "UPDATE libraries
                     SET name=?2, source_path=?3, source_identity_key=?4
                     WHERE id=?1",
                    params![library_id, name, source_path_string, source_identity_key],
                )?;
            }
        }

        if asset_needs_backfill {
            let assets = {
                let mut statement =
                    transaction.prepare("SELECT id, absolute_path FROM assets ORDER BY id")?;
                statement
                    .query_map([], |row| {
                        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
                    })?
                    .collect::<Result<Vec<_>, _>>()?
            };
            for (asset_id, absolute_path) in assets {
                let canonical_path = std::fs::canonicalize(&absolute_path)
                    .unwrap_or_else(|_| PathBuf::from(&absolute_path));
                transaction.execute(
                    "UPDATE assets SET asset_identity_key=?2 WHERE id=?1",
                    params![asset_id, identity_key(&canonical_path)],
                )?;
            }
        }

        let libraries = {
            let mut statement = transaction.prepare(
                "SELECT id, source_identity_key
                 FROM libraries
                 WHERE source_identity_key <> ''
                 ORDER BY id",
            )?;
            statement
                .query_map([], |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?
        };
        let mut duplicate_libraries = HashMap::<String, Vec<i64>>::new();
        for (library_id, source_identity_key) in &libraries {
            duplicate_libraries
                .entry(source_identity_key.clone())
                .or_default()
                .push(*library_id);
        }

        let assets = {
            let mut statement = transaction.prepare(
                "SELECT id, asset_identity_key
                 FROM assets
                 WHERE asset_identity_key <> ''
                 ORDER BY id",
            )?;
            statement
                .query_map([], |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?
        };
        let mut duplicate_assets = HashMap::<String, Vec<i64>>::new();
        for (asset_id, asset_identity_key) in &assets {
            duplicate_assets
                .entry(asset_identity_key.clone())
                .or_default()
                .push(*asset_id);
        }

        merge_duplicate_assets(&transaction, &duplicate_assets)?;
        merge_duplicate_libraries(&transaction, &duplicate_libraries)?;

        rebuild_library_hierarchy(&transaction)?;

        transaction.execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_libraries_source_identity
             ON libraries(source_identity_key)",
            [],
        )?;
        transaction.execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_assets_identity
             ON assets(asset_identity_key)",
            [],
        )?;
        transaction.commit()?;
        Ok(())
    }

    fn open(&self) -> AppResult<Connection> {
        if let Some(readiness) = &self.startup_readiness {
            readiness.ensure_ready()?;
        }
        self.open_unchecked()
    }

    fn open_unchecked(&self) -> AppResult<Connection> {
        let connection = Connection::open(&self.database_path)?;
        // 大图库删除/扫描的写事务可能持续较久，5 秒的忙等待不足以让并发写入方
        // 排队通过，会直接抛 "database is locked"；放宽到 30 秒。
        connection.busy_timeout(Duration::from_secs(30))?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        connection.create_scalar_function(
            "color_hue_palette_matches",
            8,
            FunctionFlags::SQLITE_DETERMINISTIC,
            |context| {
                let palette_json = context.get::<Option<String>>(0).ok().flatten();
                let hue_histogram_json = context.get::<Option<String>>(1).ok().flatten();
                let dominant_color_rgb = context.get::<Option<String>>(2).ok().flatten();
                let dominant_color_coverage = context.get::<Option<f64>>(3).ok().flatten();
                let dominant_color_category = context.get::<Option<String>>(4).ok().flatten();
                let center = context.get::<Option<f64>>(5).ok().flatten();
                let width = context.get::<Option<f64>>(6).ok().flatten();
                let strictness = context.get::<Option<f64>>(7).ok().flatten();
                Ok(
                    if color_hue_palette_matches(
                        palette_json.as_deref(),
                        hue_histogram_json.as_deref(),
                        dominant_color_rgb.as_deref(),
                        dominant_color_coverage,
                        dominant_color_category.as_deref(),
                        center,
                        width,
                        strictness,
                    ) {
                        1_i64
                    } else {
                        0_i64
                    },
                )
            },
        )?;
        connection.create_scalar_function(
            "asset_color_area",
            2,
            FunctionFlags::SQLITE_DETERMINISTIC,
            |context| {
                let palette_json = context.get::<Option<String>>(0)?;
                let category = context
                    .get::<Option<String>>(1)?
                    .as_deref()
                    .and_then(SortColorCategory::parse);
                Ok(category.and_then(|category| {
                    color_palette_category_area(palette_json.as_deref(), category)
                }))
            },
        )?;
        connection.create_scalar_function(
            "asset_color_saturation",
            2,
            FunctionFlags::SQLITE_DETERMINISTIC,
            |context| {
                let palette_json = context.get::<Option<String>>(0)?;
                let category = context
                    .get::<Option<String>>(1)?
                    .as_deref()
                    .and_then(SortColorCategory::parse);
                Ok(category.and_then(|category| {
                    color_palette_category_saturation(palette_json.as_deref(), category)
                }))
            },
        )?;
        connection.create_scalar_function(
            "capture_camera_label",
            2,
            FunctionFlags::SQLITE_DETERMINISTIC,
            |context| {
                let make = context.get::<Option<String>>(0)?;
                let model = context.get::<Option<String>>(1)?;
                Ok(capture_camera_label(make.as_deref(), model.as_deref()))
            },
        )?;
        connection.create_scalar_function(
            "capture_lens_label",
            1,
            FunctionFlags::SQLITE_DETERMINISTIC,
            |context| {
                let value = context.get::<Option<String>>(0)?;
                Ok(value.as_deref().and_then(normalize_capture_text))
            },
        )?;
        connection.create_scalar_function(
            "capture_shutter_seconds",
            1,
            FunctionFlags::SQLITE_DETERMINISTIC,
            |context| {
                let value = context.get::<Option<String>>(0)?;
                Ok(value.as_deref().and_then(parse_capture_shutter_seconds))
            },
        )?;
        Ok(connection)
    }

    #[cfg(test)]
    pub(crate) fn open_for_tests(&self) -> AppResult<Connection> {
        self.open()
    }

    pub fn recover_interrupted_jobs(&self) -> AppResult<()> {
        let connection = self.open()?;
        Self::recover_interrupted_jobs_with(&connection)
    }

    fn recover_interrupted_jobs_during_initialization(&self) -> AppResult<()> {
        let connection = self.open_unchecked()?;
        Self::recover_interrupted_jobs_with(&connection)
    }

    fn recover_interrupted_jobs_with(connection: &Connection) -> AppResult<()> {
        let timestamp = now();
        connection.execute(
            "UPDATE analysis_jobs
             SET status = 'interrupted', updated_at = ?1,
                 error_message = 'Application stopped before this task completed'
             WHERE status IN ('running', 'cancelling')
               AND job_type <> 'semantic_classification'",
            [&timestamp],
        )?;
        connection.execute(
            "UPDATE analysis_jobs
             SET status = 'queued', updated_at = ?1, error_message = NULL
             WHERE job_type = 'semantic_classification'
               AND status IN ('running', 'cancelling')",
            [&timestamp],
        )?;
        connection.execute(
            "UPDATE analysis_job_items SET status = 'queued', updated_at = ?1
             WHERE status = 'running'",
            [&timestamp],
        )?;
        connection.execute(
            "UPDATE assets SET semantic_status='queued'
             WHERE semantic_status='running'
               AND id IN(SELECT asset_id FROM analysis_job_items WHERE status='queued')",
            [],
        )?;
        connection.execute(
            "UPDATE libraries SET status = 'ready'
             WHERE status = 'scanning'",
            [],
        )?;
        // Recovery changes only catalog state. It never infers file ownership
        // from paths or mutates filesystem objects. A create-root intent with
        // no recorded identity is especially ambiguous and remains explicitly
        // quarantined for user reconciliation.
        connection.execute(
            "UPDATE copy_export_job_items SET
                 state=CASE state
                     WHEN 'copying' THEN 'reconcile_required'
                     WHEN 'partial' THEN 'reconcile_required'
                     WHEN 'rollback_pending' THEN 'rollback_blocked'
                     ELSE state END,
                 updated_at=?1
             WHERE state IN ('copying','partial','rollback_pending')
               AND job_id IN (
                 SELECT id FROM copy_export_jobs
                 WHERE state IN ('queued','running','cancelling','rolling_back')
               )",
            [&timestamp],
        )?;
        connection.execute(
            "UPDATE copy_export_jobs SET
                 state=CASE
                     WHEN target_root_identity_json IS NULL AND EXISTS(
                         SELECT 1 FROM file_operation_log log
                         WHERE log.job_id=copy_export_jobs.id
                           AND log.operation_kind='create_output_root'
                           AND log.state='prepared'
                     ) OR EXISTS(
                         SELECT 1 FROM copy_export_job_items item
                         WHERE item.job_id=copy_export_jobs.id
                           AND item.state IN ('reconcile_required','rollback_blocked')
                     ) THEN 'reconcile_required'
                     ELSE 'interrupted' END,
                 cancel_requested=0, updated_at=?1
             WHERE state IN ('queued','running','cancelling','rolling_back')",
            [&timestamp],
        )?;
        Ok(())
    }

    pub fn begin_scan(&self, root_path: &str, task_id: &str) -> AppResult<(i64, i64)> {
        let source_path = Path::new(root_path);
        let source_identity_key = identity_key(source_path);
        let name = library_name(source_path, root_path);
        self.begin_scan_with_identity(root_path, &source_identity_key, &name, true, task_id)
    }

    pub fn begin_scan_with_identity(
        &self,
        root_path: &str,
        source_identity_key: &str,
        name: &str,
        include_subfolder_images: bool,
        task_id: &str,
    ) -> AppResult<(i64, i64)> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        reject_source_root_overlapping_active_output(&transaction, Path::new(root_path))?;
        let timestamp = now();
        transaction.execute(
            "INSERT OR IGNORE INTO libraries(
                root_path, name, source_path, source_identity_key, created_at, status
             ) VALUES(?1, ?2, ?1, ?3, ?4, 'ready')",
            params![root_path, name, source_identity_key, timestamp],
        )?;
        transaction.execute(
            "UPDATE libraries
             SET root_path = ?2, source_path = ?2, name = ?3,
                 include_subfolder_images = ?4,
                 status = 'scanning', last_error = NULL, scan_generation = scan_generation + 1
             WHERE source_identity_key = ?1",
            params![
                source_identity_key,
                root_path,
                name,
                include_subfolder_images as i64
            ],
        )?;
        rebuild_library_hierarchy(&transaction)?;
        let (library_id, generation): (i64, i64) = transaction.query_row(
            "SELECT id, scan_generation
             FROM libraries WHERE source_identity_key = ?1",
            [source_identity_key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        transaction.execute(
            "INSERT INTO analysis_jobs(
                id, library_id, job_type, status, progress_current, progress_total,
                execution_backend, analysis_version, created_at, updated_at
             ) VALUES(?1, ?2, 'scan_and_basic_analysis', 'running', 0, 0,
                      'cpu', ?3, ?4, ?4)",
            params![
                task_id,
                library_id,
                crate::imaging::ANALYSIS_VERSION,
                timestamp
            ],
        )?;
        transaction.commit()?;
        Ok((library_id, generation))
    }

    /// Register a set of explicitly imported source roots without starting a scan.
    ///
    /// The source roots are independent Library records. Their initial parent
    /// relationship is derived from the source paths only for records that do
    /// not already have a manual relationship. Existing manual relationships
    /// are deliberately preserved.
    pub fn ensure_library_source_roots(
        &self,
        roots: &[SourceIdentity],
        include_subfolder_images: bool,
    ) -> AppResult<Vec<LibrarySourceRoot>> {
        if roots.is_empty() {
            return Err(AppError::InvalidArgument(
                "at least one source root is required".into(),
            ));
        }

        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        for root in roots {
            reject_source_root_overlapping_active_output(&transaction, &root.source_path)?;
        }
        for root in roots {
            let source_path = root.source_path.to_string_lossy().into_owned();
            let name = library_name(&root.source_path, &source_path);
            transaction.execute(
                "INSERT OR IGNORE INTO libraries(
                    root_path, name, source_path, source_identity_key, created_at, status
                 ) VALUES(?1, ?2, ?1, ?3, ?4, 'ready')",
                params![source_path, name, root.identity_key, now()],
            )?;
            transaction.execute(
                "UPDATE libraries
                 SET root_path=?2, source_path=?2, name=?3,
                     include_subfolder_images=?4
                 WHERE source_identity_key=?1",
                params![
                    root.identity_key,
                    source_path,
                    name,
                    include_subfolder_images as i64
                ],
            )?;
        }
        rebuild_library_hierarchy(&transaction)?;

        let mut registered = Vec::with_capacity(roots.len());
        for root in roots {
            let source_root = transaction.query_row(
                "SELECT id, source_path, source_identity_key
                 FROM libraries WHERE source_identity_key=?1",
                [&root.identity_key],
                |row| {
                    Ok(LibrarySourceRoot {
                        library_id: row.get(0)?,
                        source_path: PathBuf::from(row.get::<_, String>(1)?),
                        identity_key: row.get(2)?,
                    })
                },
            )?;
            registered.push(source_root);
        }
        transaction.commit()?;
        Ok(registered)
    }

    pub fn begin_existing_library_scan(&self, library_id: i64) -> AppResult<i64> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let root: Option<String> = transaction
            .query_row(
                "SELECT source_path FROM libraries WHERE id=?1",
                [library_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(root) = root else {
            return Err(AppError::NotFound(format!("library {library_id}")));
        };
        reject_source_root_overlapping_active_output(&transaction, Path::new(&root))?;
        let changed = transaction.execute(
            "UPDATE libraries
             SET status='scanning', last_error=NULL, scan_generation=scan_generation + 1
             WHERE id=?1",
            [library_id],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound(format!("library {library_id}")));
        }
        let generation = transaction.query_row(
            "SELECT scan_generation FROM libraries WHERE id=?1",
            [library_id],
            |row| row.get(0),
        )?;
        transaction.commit()?;
        Ok(generation)
    }

    pub fn library_include_subfolder_images(&self, library_id: i64) -> AppResult<bool> {
        let connection = self.open()?;
        connection
            .query_row(
                "SELECT include_subfolder_images FROM libraries WHERE id=?1",
                [library_id],
                |row| Ok(row.get::<_, i64>(0)? != 0),
            )
            .map_err(AppError::from)
    }

    pub fn set_library_parent(
        &self,
        library_id: i64,
        parent_library_id: Option<i64>,
    ) -> AppResult<bool> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let child_exists: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM libraries WHERE id=?1)",
            [library_id],
            |row| row.get(0),
        )?;
        if !child_exists {
            transaction.commit()?;
            return Ok(false);
        }

        if let Some(parent_id) = parent_library_id {
            if parent_id == library_id {
                return Err(AppError::InvalidArgument(
                    "a library cannot be its own parent".into(),
                ));
            }
            let parent_exists: bool = transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM libraries WHERE id=?1)",
                [parent_id],
                |row| row.get(0),
            )?;
            if !parent_exists {
                return Err(AppError::NotFound(format!("parent library {parent_id}")));
            }
            let parent_is_descendant: bool = transaction.query_row(
                "WITH RECURSIVE descendants(id) AS (
                     SELECT id FROM libraries WHERE parent_library_id=?1
                     UNION
                     SELECT child.id
                     FROM libraries child
                     JOIN descendants parent ON child.parent_library_id=parent.id
                 )
                 SELECT EXISTS(SELECT 1 FROM descendants WHERE id=?2)",
                params![library_id, parent_id],
                |row| row.get(0),
            )?;
            if parent_is_descendant {
                return Err(AppError::InvalidArgument(
                    "a library cannot be moved below one of its descendants".into(),
                ));
            }
        }

        transaction.execute(
            "UPDATE libraries
             SET parent_library_id=?2, parent_relation='manual'
             WHERE id=?1",
            params![library_id, parent_library_id],
        )?;
        transaction.commit()?;
        Ok(true)
    }

    /// Assign an asset to a Library for browsing without changing its actual
    /// SourceRoot owner or any source-relative path data. Assigning it back to
    /// that owner removes the manual override and restores automatic browsing.
    pub fn assign_asset_to_library(
        &self,
        asset_id: i64,
        target_library_id: i64,
    ) -> AppResult<bool> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let Some(owner_library_id) = transaction
            .query_row(
                "SELECT library_id FROM assets WHERE id=?1",
                [asset_id],
                |row| row.get::<_, i64>(0),
            )
            .optional()?
        else {
            transaction.commit()?;
            return Ok(false);
        };
        let target_exists: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM libraries WHERE id=?1)",
            [target_library_id],
            |row| row.get(0),
        )?;
        if !target_exists {
            transaction.commit()?;
            return Ok(false);
        }

        if owner_library_id == target_library_id {
            transaction.execute(
                "DELETE FROM asset_library_assignments WHERE asset_id=?1",
                [asset_id],
            )?;
        } else {
            transaction.execute(
                "INSERT INTO asset_library_assignments(asset_id, library_id, assigned_at)
                 VALUES(?1, ?2, ?3)
                 ON CONFLICT(asset_id) DO UPDATE SET
                    library_id=excluded.library_id,
                    assigned_at=excluded.assigned_at",
                params![asset_id, target_library_id, now()],
            )?;
        }
        transaction.commit()?;
        Ok(true)
    }

    pub fn update_job_progress(&self, task_id: &str, processed: u64, total: u64) -> AppResult<()> {
        let connection = self.open()?;
        connection.execute(
            "UPDATE analysis_jobs
             SET progress_current = ?2, progress_total = ?3, updated_at = ?4
             WHERE id = ?1",
            params![task_id, as_i64(processed), as_i64(total), now()],
        )?;
        Ok(())
    }

    pub fn library_source_roots(&self) -> AppResult<Vec<LibrarySourceRoot>> {
        let connection = self.open()?;
        let mut statement = connection.prepare(
            "SELECT id, source_path, source_identity_key
             FROM libraries
             WHERE source_identity_key <> ''
             ORDER BY id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(LibrarySourceRoot {
                library_id: row.get(0)?,
                source_path: PathBuf::from(row.get::<_, String>(1)?),
                identity_key: row.get(2)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    pub fn library_source_root(&self, library_id: i64) -> AppResult<Option<LibrarySourceRoot>> {
        let connection = self.open()?;
        connection
            .query_row(
                "SELECT id, source_path, source_identity_key
                 FROM libraries
                 WHERE id=?1 AND source_identity_key <> ''",
                [library_id],
                |row| {
                    Ok(LibrarySourceRoot {
                        library_id: row.get(0)?,
                        source_path: PathBuf::from(row.get::<_, String>(1)?),
                        identity_key: row.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(AppError::from)
    }

    pub fn resolve_library_owner(&self, path: &Path) -> AppResult<Option<LibrarySourceRoot>> {
        let path_key = identity_key(path);
        Ok(self
            .library_source_roots()?
            .into_iter()
            .filter(|root| is_same_or_descendant(&root.identity_key, &path_key))
            .max_by_key(|root| path_depth(&root.identity_key)))
    }

    pub fn descendant_source_roots(&self, library_id: i64) -> AppResult<Vec<LibrarySourceRoot>> {
        let connection = self.open()?;
        let mut statement = connection.prepare(
            "WITH RECURSIVE descendants(library_id) AS (
                 SELECT id FROM libraries
                  WHERE parent_library_id=?1 AND parent_relation='source'
                 UNION
                 SELECT child.id
                 FROM libraries child
             JOIN descendants parent ON child.parent_library_id=parent.library_id
                 AND child.parent_relation='source'
             )
             SELECT libraries.id, libraries.source_path, libraries.source_identity_key
             FROM libraries
             JOIN descendants ON descendants.library_id=libraries.id
             ORDER BY LENGTH(libraries.source_identity_key) DESC",
        )?;
        let rows = statement.query_map([library_id], |row| {
            Ok(LibrarySourceRoot {
                library_id: row.get(0)?,
                source_path: PathBuf::from(row.get::<_, String>(1)?),
                identity_key: row.get(2)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    /// Return every explicitly imported SourceRoot physically nested below a
    /// library's source path. This is intentionally independent of the
    /// PhotoOrganizer parent relation: ownership pruning must remain safe even
    /// after a user manually moves a Library to another branch.
    pub fn nested_source_roots(&self, library_id: i64) -> AppResult<Vec<LibrarySourceRoot>> {
        let Some(parent) = self.library_source_root(library_id)? else {
            return Ok(Vec::new());
        };
        Ok(self
            .library_source_roots()?
            .into_iter()
            .filter(|root| {
                root.library_id != library_id
                    && is_same_or_descendant(&parent.identity_key, &root.identity_key)
            })
            .collect())
    }

    pub fn complete_scan(&self, task_id: &str, library_id: i64, generation: i64) -> AppResult<u64> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let missing = transaction.execute(
            "UPDATE assets
             SET file_status = 'missing', scan_status = 'missing'
             WHERE library_id = ?1 AND last_seen_scan <> ?2 AND file_status <> 'missing'",
            params![library_id, generation],
        )? as u64;
        let timestamp = now();
        transaction.execute(
            "UPDATE libraries
             SET status = 'ready', last_scan_at = ?2, last_error = NULL
             WHERE id = ?1",
            params![library_id, timestamp],
        )?;
        transaction.execute(
            "UPDATE analysis_jobs
             SET status = 'completed', progress_current = progress_total,
                 updated_at = ?2, error_message = NULL
             WHERE id = ?1",
            params![task_id, timestamp],
        )?;
        transaction.commit()?;
        Ok(missing)
    }

    pub fn complete_library_scope(&self, library_id: i64, generation: i64) -> AppResult<u64> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let missing = transaction.execute(
            "UPDATE assets
             SET file_status = 'missing', scan_status = 'missing'
             WHERE library_id = ?1 AND last_seen_scan <> ?2 AND file_status <> 'missing'",
            params![library_id, generation],
        )? as u64;
        transaction.execute(
            "UPDATE libraries
             SET status='ready', last_scan_at=?2, last_error=NULL
             WHERE id=?1",
            params![library_id, now()],
        )?;
        transaction.commit()?;
        Ok(missing)
    }

    pub fn fail_library_scope(&self, library_id: i64, error: &str) -> AppResult<()> {
        let connection = self.open()?;
        connection.execute(
            "UPDATE libraries SET status='error', last_error=?2 WHERE id=?1",
            params![library_id, error],
        )?;
        Ok(())
    }

    pub fn cancel_scan(&self, task_id: &str, library_id: i64) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let timestamp = now();
        transaction.execute(
            "UPDATE libraries SET status = 'ready' WHERE id = ?1",
            [library_id],
        )?;
        transaction.execute(
            "UPDATE analysis_jobs SET status = 'cancelled', updated_at = ?2 WHERE id = ?1",
            params![task_id, timestamp],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn cancel_library_scope(&self, library_id: i64) -> AppResult<()> {
        let connection = self.open()?;
        connection.execute(
            "UPDATE libraries SET status='ready' WHERE id=?1",
            [library_id],
        )?;
        Ok(())
    }

    pub fn fail_scan(&self, task_id: &str, library_id: Option<i64>, error: &str) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let timestamp = now();
        if let Some(library_id) = library_id {
            transaction.execute(
                "UPDATE libraries SET status = 'error', last_error = ?2 WHERE id = ?1",
                params![library_id, error],
            )?;
        }
        transaction.execute(
            "UPDATE analysis_jobs
             SET status = 'failed', updated_at = ?2, error_message = ?3
             WHERE id = ?1",
            params![task_id, timestamp, error],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn find_existing_asset(
        &self,
        asset_identity_key: &str,
    ) -> AppResult<Option<ExistingAssetSnapshot>> {
        let connection = self.open()?;
        connection
            .query_row(
                EXISTING_ASSET_LOOKUP_SQL,
                params![asset_identity_key, crate::imaging::THUMBNAIL_SPEC],
                |row| {
                    Ok(ExistingAssetSnapshot {
                        id: row.get(0)?,
                        file_size: row.get(1)?,
                        modified_at: row.get(2)?,
                        analysis_status: row.get(3)?,
                        thumbnail_status: row.get(4)?,
                        cache_path: row.get(5)?,
                        analysis_algorithm_version: row.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(AppError::from)
    }

    pub fn touch_asset_seen(
        &self,
        asset_id: i64,
        library_id: i64,
        relative_path: &str,
        generation: i64,
    ) -> AppResult<()> {
        let connection = self.open()?;
        connection.execute(
            "UPDATE assets
                 SET library_id = ?2, relative_path = ?3,
                 file_status = 'present', scan_status = 'indexed', error_message = NULL,
                 last_seen_at = ?4, last_seen_scan = ?5
             WHERE id = ?1",
            params![asset_id, library_id, relative_path, now(), generation],
        )?;
        Ok(())
    }

    pub fn touch_assets_seen_batch(&self, items: Vec<SeenAssetWrite>) -> AppResult<()> {
        if items.is_empty() {
            return Ok(());
        }
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let timestamp = now();
        for item in items {
            transaction.execute(
                "UPDATE assets
                     SET library_id = ?2, relative_path = ?3,
                     file_status = 'present', scan_status = 'indexed', error_message = NULL,
                     last_seen_at = ?4, last_seen_scan = ?5
                 WHERE id = ?1",
                params![
                    item.asset_id,
                    item.library_id,
                    item.relative_path,
                    timestamp,
                    item.generation,
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn upsert_processed_asset(
        &self,
        library_id: i64,
        generation: i64,
        snapshot: &FileSnapshot,
        fingerprint: &str,
        processed: &ProcessedImage,
    ) -> AppResult<i64> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let asset_id = Self::upsert_processed_asset_in_transaction(
            &transaction,
            library_id,
            generation,
            snapshot,
            fingerprint,
            processed,
        )?;
        transaction.commit()?;
        Ok(asset_id)
    }

    pub fn upsert_processed_assets_batch(
        &self,
        items: &[ProcessedAssetWrite<'_>],
    ) -> AppResult<()> {
        if items.is_empty() {
            return Ok(());
        }
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        for item in items {
            Self::upsert_processed_asset_in_transaction(
                &transaction,
                item.library_id,
                item.generation,
                item.snapshot,
                item.fingerprint,
                item.processed,
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    fn upsert_processed_asset_in_transaction(
        transaction: &Transaction<'_>,
        library_id: i64,
        generation: i64,
        snapshot: &FileSnapshot,
        fingerprint: &str,
        processed: &ProcessedImage,
    ) -> AppResult<i64> {
        let timestamp = now();
        let asset_identity_key = identity_key(Path::new(&snapshot.absolute_path));
        transaction.execute(
            "INSERT INTO assets(
                library_id, asset_identity_key, absolute_path, relative_path,
                file_name, extension, file_size, modified_at, fingerprint,
                width, height, orientation, capture_time, camera_make, camera_model,
                lens_model, exposure_time, aperture, iso, focal_length,
                file_status, scan_status, analysis_status, error_message,
                first_seen_at, last_seen_at, last_seen_scan
             ) VALUES(
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                ?15, ?16, ?17, ?18, ?19, ?20, 'present', 'indexed', 'completed',
                NULL, ?21, ?21, ?22
             )
             ON CONFLICT(asset_identity_key) DO UPDATE SET
                library_id = excluded.library_id,
                relative_path = excluded.relative_path,
                file_name = excluded.file_name,
                extension = excluded.extension,
                file_size = excluded.file_size,
                modified_at = excluded.modified_at,
                fingerprint = excluded.fingerprint,
                width = excluded.width,
                height = excluded.height,
                orientation = excluded.orientation,
                capture_time = excluded.capture_time,
                camera_make = excluded.camera_make,
                camera_model = excluded.camera_model,
                lens_model = excluded.lens_model,
                exposure_time = excluded.exposure_time,
                aperture = excluded.aperture,
                iso = excluded.iso,
                focal_length = excluded.focal_length,
                file_status = 'present',
                scan_status = 'indexed',
                analysis_status = 'completed',
                error_message = NULL,
                semantic_status = CASE
                    WHEN assets.fingerprint <> excluded.fingerprint THEN 'not_analyzed'
                    ELSE assets.semantic_status
                END,
                semantic_error = CASE
                    WHEN assets.fingerprint <> excluded.fingerprint THEN NULL
                    ELSE assets.semantic_error
                END,
                semantic_analyzed_at = CASE
                    WHEN assets.fingerprint <> excluded.fingerprint THEN NULL
                    ELSE assets.semantic_analyzed_at
                END,
                classification_revision = CASE
                    WHEN assets.fingerprint <> excluded.fingerprint
                    THEN assets.classification_revision + 1
                    ELSE assets.classification_revision
                END,
                last_seen_at = excluded.last_seen_at,
                last_seen_scan = excluded.last_seen_scan",
            params![
                library_id,
                asset_identity_key,
                snapshot.absolute_path,
                snapshot.relative_path,
                snapshot.file_name,
                snapshot.extension,
                snapshot.file_size,
                snapshot.modified_at,
                fingerprint,
                i64::from(processed.width),
                i64::from(processed.height),
                i64::from(processed.exif.orientation),
                processed.exif.capture_time,
                processed.exif.camera_make,
                processed.exif.camera_model,
                processed.exif.lens_model,
                processed.exif.exposure_time,
                processed.exif.aperture,
                processed.exif.iso,
                processed.exif.focal_length,
                timestamp,
                generation,
            ],
        )?;
        let asset_id: i64 = transaction.query_row(
            "SELECT id FROM assets WHERE asset_identity_key = ?1",
            [&asset_identity_key],
            |row| row.get(0),
        )?;
        transaction.execute(
            "INSERT INTO thumbnails(
                asset_id, cache_path, spec, source_modified_at, source_size,
                status, error_message, updated_at
             ) VALUES(?1, ?2, ?3, ?4, ?5, 'ready', NULL, ?6)
             ON CONFLICT(asset_id, spec) DO UPDATE SET
                cache_path = excluded.cache_path,
                source_modified_at = excluded.source_modified_at,
                source_size = excluded.source_size,
                status = 'ready', error_message = NULL, updated_at = excluded.updated_at",
            params![
                asset_id,
                processed.thumbnail_path,
                crate::imaging::THUMBNAIL_SPEC,
                snapshot.modified_at,
                snapshot.file_size,
                timestamp,
            ],
        )?;
        let features = &processed.features;
        transaction.execute(
            "INSERT INTO tone_features(
                asset_id, brightness_mean, brightness_median, brightness_low_percentile,
                brightness_high_percentile, shadow_ratio, highlight_ratio, contrast,
                dynamic_range, tone_label, exposure_label, contrast_label,
                algorithm_version, analyzed_at
             ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(asset_id) DO UPDATE SET
                brightness_mean=excluded.brightness_mean,
                brightness_median=excluded.brightness_median,
                brightness_low_percentile=excluded.brightness_low_percentile,
                brightness_high_percentile=excluded.brightness_high_percentile,
                shadow_ratio=excluded.shadow_ratio,
                highlight_ratio=excluded.highlight_ratio,
                contrast=excluded.contrast,
                dynamic_range=excluded.dynamic_range,
                tone_label=excluded.tone_label,
                exposure_label=excluded.exposure_label,
                contrast_label=excluded.contrast_label,
                algorithm_version=excluded.algorithm_version,
                analyzed_at=excluded.analyzed_at",
            params![
                asset_id,
                features.brightness_mean,
                features.brightness_median,
                features.brightness_low_percentile,
                features.brightness_high_percentile,
                features.shadow_ratio,
                features.highlight_ratio,
                features.contrast,
                features.dynamic_range,
                features.tone_label,
                features.exposure_label,
                features.contrast_label,
                features.algorithm_version,
                timestamp,
            ],
        )?;
        transaction.execute(
            "INSERT INTO color_features(
                asset_id, saturation_mean, saturation_median, chroma_mean, dominant_color_rgb,
                dominant_color_category, dominant_colors_json, hue_histogram_json,
                warmth_score, neutral_ratio, colorfulness, monochrome_probability,
                dominant_color_coverage, saturation_label, algorithm_version, analyzed_at
             ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
             ON CONFLICT(asset_id) DO UPDATE SET
                saturation_mean=excluded.saturation_mean,
                saturation_median=excluded.saturation_median,
                chroma_mean=excluded.chroma_mean,
                dominant_color_rgb=excluded.dominant_color_rgb,
                dominant_color_category=excluded.dominant_color_category,
                dominant_colors_json=excluded.dominant_colors_json,
                hue_histogram_json=excluded.hue_histogram_json,
                warmth_score=excluded.warmth_score,
                neutral_ratio=excluded.neutral_ratio,
                colorfulness=excluded.colorfulness,
                monochrome_probability=excluded.monochrome_probability,
                dominant_color_coverage=excluded.dominant_color_coverage,
                saturation_label=excluded.saturation_label,
                algorithm_version=excluded.algorithm_version,
                analyzed_at=excluded.analyzed_at",
            params![
                asset_id,
                features.saturation_mean,
                features.saturation_median,
                features.chroma_mean,
                features.dominant_color_rgb,
                features.dominant_color_category,
                features.dominant_colors_json,
                features.hue_histogram_json,
                features.warmth_score,
                features.neutral_ratio,
                features.colorfulness,
                features.monochrome_probability,
                features.dominant_color_coverage,
                features.saturation_label,
                features.algorithm_version,
                timestamp,
            ],
        )?;
        Ok(asset_id)
    }

    pub fn upsert_failed_asset(
        &self,
        library_id: i64,
        generation: i64,
        snapshot: &FileSnapshot,
        fingerprint: &str,
        error: &str,
    ) -> AppResult<i64> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let timestamp = now();
        let asset_identity_key = identity_key(Path::new(&snapshot.absolute_path));
        transaction.execute(
            "INSERT INTO assets(
                library_id, asset_identity_key, absolute_path, relative_path,
                file_name, extension, file_size, modified_at, fingerprint,
                file_status, scan_status, analysis_status, error_message,
                first_seen_at, last_seen_at, last_seen_scan
             ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'present', 'failed',
                      'failed', ?10, ?11, ?11, ?12)
             ON CONFLICT(asset_identity_key) DO UPDATE SET
                library_id=excluded.library_id,
                relative_path=excluded.relative_path,
                file_name=excluded.file_name,
                extension=excluded.extension,
                file_size=excluded.file_size,
                modified_at=excluded.modified_at,
                fingerprint=excluded.fingerprint,
                width=NULL, height=NULL,
                file_status='present', scan_status='failed', analysis_status='failed',
                error_message=excluded.error_message,
                semantic_status='not_analyzed', semantic_error=NULL, semantic_analyzed_at=NULL,
                last_seen_at=excluded.last_seen_at,
                last_seen_scan=excluded.last_seen_scan",
            params![
                library_id,
                asset_identity_key,
                snapshot.absolute_path,
                snapshot.relative_path,
                snapshot.file_name,
                snapshot.extension,
                snapshot.file_size,
                snapshot.modified_at,
                fingerprint,
                error,
                timestamp,
                generation,
            ],
        )?;
        let asset_id: i64 = transaction.query_row(
            "SELECT id FROM assets WHERE asset_identity_key=?1",
            [&asset_identity_key],
            |row| row.get(0),
        )?;
        transaction.execute(
            "INSERT INTO thumbnails(
                asset_id, cache_path, spec, source_modified_at, source_size,
                status, error_message, updated_at
             ) VALUES(?1, '', ?2, ?3, ?4, 'failed', ?5, ?6)
             ON CONFLICT(asset_id, spec) DO UPDATE SET
                status='failed', error_message=excluded.error_message,
                source_modified_at=excluded.source_modified_at,
                source_size=excluded.source_size, updated_at=excluded.updated_at",
            params![
                asset_id,
                crate::imaging::THUMBNAIL_SPEC,
                snapshot.modified_at,
                snapshot.file_size,
                error,
                timestamp,
            ],
        )?;
        transaction.commit()?;
        Ok(asset_id)
    }

    pub fn list_libraries(&self) -> AppResult<Vec<LibrarySummary>> {
        let connection = self.open()?;
        let mut statement = connection.prepare(
            "WITH RECURSIVE library_scope(root_id, library_id) AS (
                 SELECT id, id FROM libraries
                 UNION
                 SELECT scope.root_id, child.id
                 FROM library_scope scope
                 JOIN libraries child ON child.parent_library_id = scope.library_id
                     AND child.parent_relation='source'
             )
             SELECT l.id, l.root_path, l.name, l.source_path, l.source_identity_key,
                    l.parent_library_id, l.display_order, l.created_at, l.last_scan_at, l.status,
                    COUNT(a.id) AS asset_count,
                    COALESCE(SUM(CASE WHEN a.file_status='present' THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN a.file_status='missing' THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN a.file_status='present'
                                      AND a.analysis_status='completed'
                                      AND a.semantic_status NOT IN ('completed')
                                      THEN 1 ELSE 0 END), 0)
             FROM libraries l
             LEFT JOIN library_scope scope ON scope.root_id = l.id
             LEFT JOIN assets a
                ON a.library_id = scope.library_id
             GROUP BY l.id
             ORDER BY l.display_order ASC,
                      COALESCE(l.last_scan_at, l.created_at) DESC, l.id DESC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(LibrarySummary {
                id: row.get(0)?,
                root_path: row.get(1)?,
                name: row.get(2)?,
                source_path: row.get(3)?,
                source_identity_key: row.get(4)?,
                parent_library_id: row.get(5)?,
                display_order: row.get(6)?,
                created_at: row.get(7)?,
                last_scan_at: row.get(8)?,
                status: row.get(9)?,
                asset_count: row.get(10)?,
                present_count: row.get(11)?,
                missing_count: row.get(12)?,
                semantic_pending_count: row.get(13)?,
            })
        })?;
        let mut libraries = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(AppError::from)?;
        for library in &mut libraries {
            if library.status == "ready" && !Path::new(&library.source_path).is_dir() {
                library.status = "unavailable".into();
            }
        }
        Ok(libraries)
    }

    pub fn asset_source(&self, asset_id: i64) -> AppResult<(PathBuf, String)> {
        let connection = self.open()?;
        connection
            .query_row(
                "SELECT absolute_path, fingerprint FROM assets WHERE id=?1",
                [asset_id],
                |row| Ok((PathBuf::from(row.get::<_, String>(0)?), row.get(1)?)),
            )
            .map_err(AppError::from)
    }

    /// Remove only the indexed representation of a library. Assets are
    /// reassigned to the most specific remaining source root before the
    /// library row is deleted. Source directories are never opened or
    /// modified here.
    pub fn remove_library_with_reconciliation(
        &self,
        library_id: i64,
    ) -> AppResult<LibraryRemovalResult> {
        let mut connection = self.open()?;

        // 第一段短事务：存在性/占用校验 + 剩余根快照。
        let remaining_roots = {
            let transaction = connection.transaction()?;
            let exists: bool = transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM libraries WHERE id=?1)",
                [library_id],
                |row| row.get(0),
            )?;
            if !exists {
                transaction.commit()?;
                return Ok(LibraryRemovalResult::default());
            }

            let has_active_copy: bool = transaction.query_row(
                "SELECT EXISTS(
                     SELECT 1
                     FROM copy_export_jobs j
                     JOIN organization_plan_items_v2 p ON p.plan_id=j.plan_id
                     WHERE p.library_id=?1
                       AND j.state IN ('queued','running','cancelling','rolling_back')
                 )",
                [library_id],
                |row| row.get(0),
            )?;
            if has_active_copy {
                return Err(AppError::InvalidArgument(
                    "this source is referenced by an active copy export and cannot be removed yet"
                        .into(),
                ));
            }

            let remaining_roots = {
                let mut statement = transaction.prepare(
                    "SELECT id, source_path, source_identity_key
                     FROM libraries
                     WHERE id <> ?1 AND source_identity_key <> ''
                     ORDER BY id",
                )?;
                statement
                    .query_map([library_id], |row| {
                        Ok(LibrarySourceRoot {
                            library_id: row.get(0)?,
                            source_path: PathBuf::from(row.get::<_, String>(1)?),
                            identity_key: row.get(2)?,
                        })
                    })?
                    .collect::<Result<Vec<_>, _>>()?
            };
            transaction.commit()?;
            remaining_roots
        };

        // 第二段：按批处理资产，每批一个事务。大图库（数万资产）若放在单个
        // 写事务里逐行改删，会长时间独占写锁，导致并发导入/扫描写入等待超过
        // busy_timeout 后报 "database is locked"。
        let mut removed_preview_asset_ids = Vec::new();
        let mut candidate_cache_paths = HashSet::<String>::new();
        let mut last_asset_id = 0_i64;
        loop {
            let transaction = connection.transaction()?;
            let affected_assets = {
                let mut statement = transaction.prepare(
                    "SELECT a.id, a.absolute_path, a.file_status, t.cache_path
                     FROM assets a
                     LEFT JOIN thumbnails t
                       ON t.asset_id=a.id AND t.spec=?3
                     WHERE a.library_id=?1 AND a.id>?2
                     ORDER BY a.id
                     LIMIT ?4",
                )?;
                statement
                    .query_map(
                        params![
                            library_id,
                            last_asset_id,
                            crate::imaging::THUMBNAIL_SPEC,
                            LIBRARY_REMOVAL_BATCH_SIZE
                        ],
                        |row| {
                            Ok((
                                row.get::<_, i64>(0)?,
                                PathBuf::from(row.get::<_, String>(1)?),
                                row.get::<_, String>(2)?,
                                row.get::<_, Option<String>>(3)?,
                            ))
                        },
                    )?
                    .collect::<Result<Vec<_>, _>>()?
            };
            let Some((last_id, ..)) = affected_assets.last() else {
                break;
            };
            last_asset_id = *last_id;

            {
                let mut reassign_statement = transaction.prepare(
                    "UPDATE assets
                     SET library_id=?2, relative_path=?3, file_status=?4
                     WHERE id=?1",
                )?;
                let mut delete_statement = transaction.prepare("DELETE FROM assets WHERE id=?1")?;
                for (asset_id, absolute_path, file_status, cache_path) in affected_assets {
                    let path_key = identity_key(&absolute_path);
                    let owner = remaining_roots
                        .iter()
                        .filter(|root| is_same_or_descendant(&root.identity_key, &path_key))
                        .max_by_key(|root| path_depth(&root.identity_key));
                    if let Some(owner) = owner {
                        let relative_path =
                            relative_path_for_owner(&owner.source_path, &absolute_path);
                        reassign_statement.execute(params![
                            asset_id,
                            owner.library_id,
                            relative_path,
                            file_status
                        ])?;
                    } else {
                        delete_statement.execute([asset_id])?;
                        removed_preview_asset_ids.push(asset_id);
                        if let Some(cache_path) = cache_path {
                            candidate_cache_paths.insert(cache_path);
                        }
                    }
                }
            }
            transaction.commit()?;
        }

        // 第三段短事务：缩略图缓存引用核查 + 删除库行 + 重建层级。
        let candidate_cache_paths = candidate_cache_paths.into_iter().collect::<Vec<_>>();
        let mut removed_thumbnail_cache_paths = Vec::new();
        {
            let transaction = connection.transaction()?;
            for paths in candidate_cache_paths.chunks(SQLITE_IN_QUERY_BATCH_SIZE) {
                let placeholders = std::iter::repeat_n("?", paths.len())
                    .collect::<Vec<_>>()
                    .join(",");
                let sql = format!(
                    "SELECT DISTINCT cache_path FROM thumbnails WHERE cache_path IN ({placeholders})"
                );
                let values = paths
                    .iter()
                    .map(|path| Value::Text(path.clone()))
                    .collect::<Vec<_>>();
                let still_referenced = {
                    let mut statement = transaction.prepare(&sql)?;
                    statement
                        .query_map(params_from_iter(values.iter()), |row| {
                            row.get::<_, String>(0)
                        })?
                        .collect::<Result<HashSet<_>, _>>()?
                };
                for cache_path in paths {
                    if !still_referenced.contains(cache_path) {
                        removed_thumbnail_cache_paths.push(PathBuf::from(cache_path));
                    }
                }
            }

            transaction.execute("DELETE FROM libraries WHERE id=?1", [library_id])?;
            rebuild_library_hierarchy(&transaction)?;
            transaction.commit()?;
        }
        Ok(LibraryRemovalResult {
            removed: true,
            removed_preview_asset_ids,
            removed_thumbnail_cache_paths,
        })
    }

    pub fn remove_library(&self, library_id: i64) -> AppResult<bool> {
        Ok(self.remove_library_with_reconciliation(library_id)?.removed)
    }

    /// Every thumbnail cache path that is still owned by a live asset row.
    ///
    /// Person-crop files are written next to their base thumbnail without a
    /// database row, so cache sweeping has to start from this referenced set
    /// instead of from the directory listing alone.
    pub fn referenced_thumbnail_cache_paths(&self) -> AppResult<HashSet<String>> {
        let connection = self.open()?;
        let mut statement = connection.prepare("SELECT DISTINCT cache_path FROM thumbnails")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        rows.collect::<Result<HashSet<_>, _>>()
            .map_err(AppError::from)
    }

    /// Hand freed SQLite pages back to the filesystem.
    ///
    /// `DELETE` only moves pages onto the freelist; without this the catalog
    /// file keeps its peak size forever (a removed library left 716 MB of free
    /// pages behind in a 750 MB file). Incremental vacuum is used when the
    /// catalog already runs in `auto_vacuum=INCREMENTAL`, otherwise a full
    /// `VACUUM` rewrites the file.
    pub fn reclaim_unused_space(&self) -> AppResult<SpaceReclaimReport> {
        let connection = self.open()?;
        let page_size: i64 = connection.query_row("PRAGMA page_size", [], |row| row.get(0))?;
        let freelist_before: i64 =
            connection.query_row("PRAGMA freelist_count", [], |row| row.get(0))?;
        let auto_vacuum: i64 = connection.query_row("PRAGMA auto_vacuum", [], |row| row.get(0))?;
        if freelist_before == 0 {
            return Ok(SpaceReclaimReport {
                freed_pages: 0,
                freed_bytes: 0,
                page_size,
                vacuumed: false,
            });
        }
        if auto_vacuum == 2 {
            connection.execute_batch("PRAGMA incremental_vacuum;")?;
        } else {
            // VACUUM cannot run inside a transaction and needs exclusive access;
            // the 30s busy timeout lets concurrent readers drain first.
            connection.execute_batch("VACUUM;")?;
        }
        connection.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        let freelist_after: i64 =
            connection.query_row("PRAGMA freelist_count", [], |row| row.get(0))?;
        let freed_pages = (freelist_before - freelist_after).max(0);
        Ok(SpaceReclaimReport {
            freed_pages,
            freed_bytes: freed_pages * page_size,
            page_size,
            vacuumed: auto_vacuum != 2,
        })
    }

    /// Drop organization/export history that can never be replayed again.
    ///
    /// `organization_plans_v2`, `organization_plan_items_v2`, `copy_export_jobs`
    /// and `copy_export_job_items` have no delete path at all, and their
    /// `asset_id` / `library_id` columns carry no foreign key, so removing a
    /// library used to leave every plan snapshot behind forever. Plans are
    /// pruned when every item points at a library that no longer exists, or
    /// when they fall outside the newest `keep_newest_plans` snapshots. Plans
    /// that still have a job needing attention are always preserved.
    pub fn prune_organization_history(&self, keep_newest_plans: usize) -> AppResult<usize> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let active_states = "('queued','running','cancelling','rolling_back','reconcile_required')";
        let doomed = {
            let mut statement = transaction.prepare(&format!(
                "SELECT id FROM organization_plans_v2
                 WHERE NOT EXISTS (
                           SELECT 1 FROM copy_export_jobs j
                           WHERE j.plan_id = organization_plans_v2.id
                             AND j.state IN {active_states}
                       )
                   AND (
                       (
                           EXISTS (
                               SELECT 1 FROM organization_plan_items_v2 i
                               WHERE i.plan_id = organization_plans_v2.id
                           )
                           AND NOT EXISTS (
                               SELECT 1 FROM organization_plan_items_v2 i
                               WHERE i.plan_id = organization_plans_v2.id
                                 AND EXISTS (
                                     SELECT 1 FROM libraries l WHERE l.id = i.library_id
                                 )
                           )
                       )
                       OR id NOT IN (
                           SELECT id FROM organization_plans_v2
                           ORDER BY created_at DESC, id DESC
                           LIMIT ?1
                       )
                   )"
            ))?;
            let rows =
                statement.query_map([keep_newest_plans as i64], |row| row.get::<_, String>(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for plan_id in &doomed {
            // RESTRICT order: log rows -> job items -> jobs -> plan items -> plan.
            transaction.execute(
                "DELETE FROM file_operation_log
                 WHERE job_id IN (SELECT id FROM copy_export_jobs WHERE plan_id=?1)",
                [plan_id],
            )?;
            transaction.execute(
                "DELETE FROM copy_export_job_items
                 WHERE job_id IN (SELECT id FROM copy_export_jobs WHERE plan_id=?1)",
                [plan_id],
            )?;
            transaction.execute("DELETE FROM copy_export_jobs WHERE plan_id=?1", [plan_id])?;
            transaction.execute(
                "DELETE FROM organization_plan_items_v2 WHERE plan_id=?1",
                [plan_id],
            )?;
            transaction.execute("DELETE FROM organization_plans_v2 WHERE id=?1", [plan_id])?;
        }
        transaction.commit()?;
        Ok(doomed.len())
    }

    pub fn active_job_ids_for_library(&self, library_id: i64) -> AppResult<Vec<(String, String)>> {
        let connection = self.open()?;
        let mut statement = connection.prepare(
            "SELECT id, job_type FROM analysis_jobs
             WHERE library_id=?1 AND status IN ('queued','running','paused','cancelling')",
        )?;
        let rows = statement.query_map([library_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    pub fn library_cache_entries(
        &self,
        library_id: i64,
    ) -> AppResult<Vec<(i64, String, Option<PathBuf>)>> {
        let connection = self.open()?;
        let mut statement = connection.prepare(
            "SELECT a.id, a.fingerprint, t.cache_path
             FROM assets a
             LEFT JOIN thumbnails t ON t.asset_id=a.id
             WHERE a.library_id=?1",
        )?;
        let rows = statement.query_map([library_id], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get::<_, Option<String>>(2)?.map(PathBuf::from),
            ))
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    pub fn list_assets(
        &self,
        library_id: i64,
        sort: AssetSortField,
        direction: SortDirection,
        page: u32,
        page_size: u32,
        filter: &AssetFilter,
    ) -> AppResult<AssetPage> {
        let query = legacy_asset_query(library_id, sort, direction, page, page_size, filter);
        self.query_assets(&query)
    }

    pub fn query_assets(&self, query: &AssetQuery) -> AppResult<AssetPage> {
        let full = self.query_assets_full(query)?;
        Ok(AssetPage {
            items: full.items.iter().map(AssetGridItem::from).collect(),
            total: full.total,
            page: full.page,
            page_size: full.page_size,
        })
    }

    /// Return all matching IDs without loading grid metadata or applying page limits.
    pub fn query_matching_asset_ids(&self, query: &AssetQuery) -> AppResult<Vec<i64>> {
        validate_asset_query(query)?;
        let (where_sql, values) = asset_filter_sql(query);
        let sql = format!(
            "SELECT a.id FROM assets a{} WHERE {where_sql} ORDER BY a.id",
            asset_filter_joins(&query.filter)
        );
        let connection = self.open()?;
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(params_from_iter(values.iter()), |row| row.get(0))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    /// Count each subject using the same predicates as the grid. Materialize the
    /// non-subject scope once so all options share the same snapshot and filters.
    pub fn query_subject_counts(&self, query: &AssetQuery) -> AppResult<Vec<SemanticGroupSummary>> {
        validate_asset_query(query)?;
        let mut scope = query.clone();
        scope.filter.auxiliary_tags.clear();
        scope.filter.excluded_auxiliary_tags.clear();
        let (scope_where, mut values) = asset_filter_sql(&scope);
        let mut sql = format!(
            "WITH matching_assets AS MATERIALIZED (SELECT DISTINCT a.id FROM assets a{} WHERE {scope_where}) ",
            asset_filter_joins(&scope.filter)
        );
        let labels = [
            ("single_person", "单人"),
            ("multiple_people", "多人"),
            ("cat", "猫"),
            ("dog", "狗"),
            ("bird", "鸟"),
            ("other_animal", "其他动物"),
            ("car", "汽车"),
            ("bicycle", "自行车"),
            ("other_vehicle", "其他交通工具"),
            ("food", "美食"),
            ("plant", "植物"),
            (SUBJECT_UNKNOWN_FILTER_ID, "未知"),
        ];
        for (index, (id, _)) in labels.iter().enumerate() {
            let mut option = AssetQuery {
                root: AssetQueryRoot::All,
                filter: AssetFilter {
                    auxiliary_tags: vec![(*id).to_owned()],
                    ..AssetFilter::default()
                },
                ..scope.clone()
            };
            option.filter.semantic_match = SemanticMatchMode::Any;
            let (predicate, option_values) = asset_filter_sql(&option);
            if index > 0 {
                sql.push_str(" UNION ALL ");
            }
            sql.push_str(&format!("SELECT {index}, COUNT(DISTINCT a.id) FROM assets a JOIN matching_assets matched ON matched.id=a.id WHERE {predicate}"));
            values.extend(option_values);
        }
        let connection = self.open()?;
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(params_from_iter(values.iter()), |row| {
            let index: usize = row.get::<_, i64>(0)? as usize;
            let (id, name) = labels[index];
            Ok(SemanticGroupSummary {
                label_id: id.into(),
                display_name: name.into(),
                category_group: "subject".into(),
                asset_count: row.get(1)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    pub fn query_capture_metadata_options(
        &self,
        query: &AssetQuery,
        field: CaptureMetadataField,
    ) -> AppResult<Vec<CaptureMetadataOption>> {
        validate_asset_query(query)?;
        let mut facet_query = query.clone();
        match field {
            CaptureMetadataField::Camera => facet_query.filter.capture_metadata.camera.clear(),
            CaptureMetadataField::Lens => facet_query.filter.capture_metadata.lens.clear(),
            CaptureMetadataField::FocalLength => {
                facet_query.filter.capture_metadata.focal_length.clear()
            }
            CaptureMetadataField::Shutter => facet_query.filter.capture_metadata.shutter.clear(),
            CaptureMetadataField::Aperture => facet_query.filter.capture_metadata.aperture.clear(),
            CaptureMetadataField::Iso => facet_query.filter.capture_metadata.iso.clear(),
        }

        let (where_sql, values) = asset_filter_sql(&facet_query);
        let joins = asset_filter_joins(&facet_query.filter);
        let expression = capture_metadata_value_sql(field);
        let valid = capture_metadata_valid_sql(field);
        let ordering = match field {
            CaptureMetadataField::Camera | CaptureMetadataField::Lens => {
                "value COLLATE NOCASE ASC, value ASC"
            }
            _ => "value ASC",
        };
        let sql = format!(
            "SELECT {expression} AS value, COUNT(DISTINCT a.id) AS asset_count
             FROM assets a{joins}
             WHERE ({where_sql}) AND ({valid})
             GROUP BY value
             ORDER BY {ordering}"
        );
        let connection = self.open()?;
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(params_from_iter(values.iter()), |row| {
            let asset_count = row.get(1)?;
            match field {
                CaptureMetadataField::Camera | CaptureMetadataField::Lens => {
                    let value: String = row.get(0)?;
                    Ok(CaptureMetadataOption {
                        label: value.clone(),
                        value,
                        asset_count,
                    })
                }
                CaptureMetadataField::FocalLength => {
                    let number: f64 = row.get(0)?;
                    let value = capture_number_key(number, 6);
                    Ok(CaptureMetadataOption {
                        label: format!("{} mm", format_capture_number(number, 6)),
                        value,
                        asset_count,
                    })
                }
                CaptureMetadataField::Shutter => {
                    let number: f64 = row.get(0)?;
                    let value = capture_number_key(number, 9);
                    Ok(CaptureMetadataOption {
                        label: format_capture_shutter_label(number),
                        value,
                        asset_count,
                    })
                }
                CaptureMetadataField::Aperture => {
                    let number: f64 = row.get(0)?;
                    let value = capture_number_key(number, 3);
                    Ok(CaptureMetadataOption {
                        label: format!("f/{}", format_capture_number(number, 3)),
                        value,
                        asset_count,
                    })
                }
                CaptureMetadataField::Iso => {
                    let number: i64 = row.get(0)?;
                    let value = number.to_string();
                    Ok(CaptureMetadataOption {
                        label: format!("ISO {number}"),
                        value,
                        asset_count,
                    })
                }
            }
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    pub fn query_asset_groups(
        &self,
        query: &AssetQuery,
        group_by: AssetGroupBy,
        page: u32,
        page_size: u32,
    ) -> AppResult<AssetGroupPage> {
        validate_asset_query(query)?;
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let page_size = page_size.clamp(1, 500);
        let page = page.max(1);
        let offset = i64::from(page.saturating_sub(1)) * i64::from(page_size);
        let (ctes, values) = asset_group_ctes(query, group_by);
        let group_count = transaction.query_row(
            &format!(
                "WITH {ctes}
                 SELECT COUNT(*) FROM (
                     SELECT group_key FROM group_values GROUP BY group_key
                 )"
            ),
            params_from_iter(values.iter()),
            |row| row.get(0),
        )?;
        let global_unique_total = transaction.query_row(
            &format!("WITH {ctes} SELECT COUNT(*) FROM matching_assets"),
            params_from_iter(values.iter()),
            |row| row.get(0),
        )?;
        let mut group_values = values;
        group_values.push(Value::Integer(i64::from(page_size)));
        group_values.push(Value::Integer(offset));
        let mut statement = transaction.prepare(&format!(
            "WITH {ctes}
             SELECT group_key, COUNT(DISTINCT asset_id) AS unique_count
             FROM group_values
             GROUP BY group_key
             ORDER BY group_key COLLATE NOCASE ASC, group_key ASC
             LIMIT ? OFFSET ?"
        ))?;
        let groups = statement
            .query_map(params_from_iter(group_values.iter()), |row| {
                Ok(AssetGroupSummary {
                    key: row.get(0)?,
                    label: None,
                    unique_count: row.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(statement);
        transaction.commit()?;
        Ok(AssetGroupPage {
            groups,
            group_count,
            global_unique_total,
            page,
            page_size,
        })
    }

    pub fn query_assets_in_group(
        &self,
        query: &AssetQuery,
        group_by: AssetGroupBy,
        group_key: &str,
        page: u32,
        page_size: u32,
    ) -> AppResult<AssetPage> {
        let query = AssetQuery {
            page,
            page_size,
            ..query.clone()
        };
        let full = self.query_assets_full_for_group(&query, Some((group_by, group_key)))?;
        Ok(AssetPage {
            items: full.items.iter().map(AssetGridItem::from).collect(),
            total: full.total,
            page: full.page,
            page_size: full.page_size,
        })
    }

    pub fn query_asset_membership(
        &self,
        query: &AssetQuery,
        asset_id: i64,
    ) -> AppResult<Option<AssetGridItem>> {
        let query = AssetQuery {
            page: 1,
            page_size: 1,
            ..query.clone()
        };
        let full = self.query_assets_full_for_asset(&query, asset_id)?;
        Ok(full.items.first().map(AssetGridItem::from))
    }

    /// Zero-based row position of an asset inside the full filtered query.
    /// Returns `None` when the asset does not match the query at all.
    pub fn query_asset_position(
        &self,
        query: &AssetQuery,
        asset_id: i64,
    ) -> AppResult<Option<i64>> {
        validate_asset_query(query)?;
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let (where_sql, mut values) = asset_filter_sql(query);
        values.push(Value::Integer(asset_id));
        let ordering = query
            .sort
            .order_by_sql(query.direction, query.sort_color.unwrap_or_default());
        let sql = format!(
            "WITH positioned_assets AS (
                 SELECT a.id,
                        ROW_NUMBER() OVER (
                            ORDER BY {ordering}, a.file_name COLLATE NOCASE ASC, a.id ASC
                        ) - 1 AS query_position
                 FROM assets a
                 LEFT JOIN tone_features tf ON tf.asset_id=a.id
                 LEFT JOIN color_features cf ON cf.asset_id=a.id
                 WHERE {where_sql}
             )
             SELECT query_position FROM positioned_assets WHERE id=?"
        );
        let position = transaction
            .query_row(&sql, params_from_iter(values.iter()), |row| row.get(0))
            .optional()?;
        transaction.commit()?;
        Ok(position)
    }

    pub fn query_asset_neighbor(
        &self,
        query: &AssetQuery,
        asset_id: i64,
        direction: AssetNeighborDirection,
    ) -> AppResult<Option<AssetGridItem>> {
        validate_asset_query(query)?;
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let (where_sql, mut values) = asset_filter_sql(query);
        let row_delta = match direction {
            AssetNeighborDirection::Next => 1,
            AssetNeighborDirection::Previous => -1,
        };
        values.push(Value::Integer(row_delta));
        values.push(Value::Integer(asset_id));
        let ordering = query
            .sort
            .order_by_sql(query.direction, query.sort_color.unwrap_or_default());
        let sql = format!(
            "WITH positioned_assets AS (
                 SELECT a.id,
                        ROW_NUMBER() OVER (
                            ORDER BY {ordering}, a.file_name COLLATE NOCASE ASC, a.id ASC
                        ) AS query_position
                 FROM assets a
                 LEFT JOIN tone_features tf ON tf.asset_id=a.id
                 LEFT JOIN color_features cf ON cf.asset_id=a.id
                 WHERE {where_sql}
             )
             SELECT neighbor.id
             FROM positioned_assets current
             JOIN positioned_assets neighbor
               ON neighbor.query_position=current.query_position+?
             WHERE current.id=?",
        );
        let neighbor_id = transaction
            .query_row(&sql, params_from_iter(values.iter()), |row| row.get(0))
            .optional()?;
        let neighbor = match neighbor_id {
            Some(neighbor_id) => {
                let page_query = AssetQuery {
                    page: 1,
                    page_size: 1,
                    ..query.clone()
                };
                let full = Self::query_assets_full_with_constraints_on(
                    &transaction,
                    &page_query,
                    None,
                    Some(neighbor_id),
                )?;
                full.items.first().map(AssetGridItem::from)
            }
            None => None,
        };
        transaction.commit()?;
        Ok(neighbor)
    }

    /// Load a complete query result for workflow services that need to inspect
    /// every matching asset. The same root, filter, count and pagination SQL
    /// powers the grid command; this helper only walks its pages inside Rust.
    pub fn list_assets_for_query(&self, query: &AssetQuery) -> AppResult<Vec<AssetListItem>> {
        validate_asset_query(query)?;
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let mut page = 1;
        let mut items = Vec::new();
        loop {
            let paged_query = AssetQuery {
                page,
                page_size: 500,
                ..query.clone()
            };
            let result = Self::query_assets_full_with_constraints_on(
                &transaction,
                &paged_query,
                None,
                None,
            )?;
            let reached_end = result.items.len() < result.page_size as usize;
            items.extend(result.items);
            if reached_end || items.len() as i64 >= result.total {
                break;
            }
            page += 1;
        }
        transaction.commit()?;
        Ok(items)
    }

    /// Freeze all members of an organization scope from one SQLite read
    /// transaction. Browse page fields are deliberately ignored for Query;
    /// ExplicitAssets are resolved across every Source by globally unique ID.
    pub(crate) fn snapshot_organization_scope_v2(
        &self,
        scope: &OrganizationPlanScopeV2,
    ) -> AppResult<OrganizationScopeSnapshotV2> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let snapshot = Self::snapshot_organization_scope_v2_on(&transaction, scope)?;
        transaction.commit()?;
        Ok(snapshot)
    }

    fn snapshot_organization_scope_v2_on(
        connection: &Connection,
        scope: &OrganizationPlanScopeV2,
    ) -> AppResult<OrganizationScopeSnapshotV2> {
        let mut assets = Vec::new();
        let mut missing_explicit_asset_ids = Vec::new();

        match scope {
            OrganizationPlanScopeV2::Query { query } => {
                validate_asset_query(query)?;
                let mut page = 1_u32;
                loop {
                    let query_page = AssetQuery {
                        page,
                        page_size: 500,
                        ..query.as_ref().clone()
                    };
                    let result = Self::query_assets_full_with_constraints_on(
                        connection,
                        &query_page,
                        None,
                        None,
                    )?;
                    let done = result.items.len() < result.page_size as usize
                        || assets.len().saturating_add(result.items.len()) as i64 >= result.total;
                    assets.extend(result.items);
                    if done {
                        break;
                    }
                    page = page.saturating_add(1);
                }
            }
            OrganizationPlanScopeV2::ExplicitAssets { asset_ids } => {
                let mut ids = asset_ids.clone();
                ids.sort_unstable();
                ids.dedup();
                let query = AssetQuery {
                    version: ASSET_QUERY_VERSION,
                    root: AssetQueryRoot::All,
                    include_descendants: false,
                    filter: AssetFilter::default(),
                    sort: AssetSortField::FileName,
                    sort_color: None,
                    direction: SortDirection::Asc,
                    page: 1,
                    page_size: 1,
                };
                for asset_id in ids {
                    let result = Self::query_assets_full_with_constraints_on(
                        connection,
                        &query,
                        None,
                        Some(asset_id),
                    )?;
                    if let Some(asset) = result.items.into_iter().next() {
                        assets.push(asset);
                    } else {
                        missing_explicit_asset_ids.push(asset_id);
                    }
                }
            }
        }

        let mut snapshots = Vec::with_capacity(assets.len());
        for asset in assets {
            let (fingerprint_blake3, classification_revision, source_root_path): (
                String,
                i64,
                String,
            ) = connection.query_row(
                "SELECT a.fingerprint, a.classification_revision, l.source_path
                 FROM assets a
                 JOIN libraries l ON l.id=a.library_id
                 WHERE a.id=?1",
                [asset.id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?;
            snapshots.push(OrganizationScopeAssetSnapshot {
                asset,
                fingerprint_blake3,
                classification_revision,
                source_root_path: PathBuf::from(source_root_path),
            });
        }
        Ok(OrganizationScopeSnapshotV2 {
            assets: snapshots,
            missing_explicit_asset_ids,
        })
    }

    /// Persist the complete immutable preview, including every frozen item,
    /// before returning a page to the UI.
    pub fn save_organization_plan_v2(
        &self,
        request: &CreateOrganizationPlanV2Request,
        plan: &OrganizationPlanV2,
        target_parent_path: &Path,
        target_parent_identity: &DurableFileIdentity,
        protected_roots: &[ProtectedRoot],
    ) -> AppResult<()> {
        if plan.items.len() as u64 != plan.item_total {
            return Err(AppError::InvalidArgument(
                "the complete plan item snapshot is required for persistence".into(),
            ));
        }
        let timestamp = now();
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO organization_plans_v2(
                id, snapshot_version, query_version, scope_json, rules_json,
                target_parent_path, target_parent_identity_json, target_child_name,
                target_root_path, target_root_state, protected_roots_json,
                summary_json, snapshot_blake3, status, created_at, updated_at
             ) VALUES(?1, 2, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'expected_absent',
                      ?9, ?10, ?11, ?12, ?13, ?13)",
            params![
                plan.summary.plan_id,
                ASSET_QUERY_VERSION,
                serde_json::to_string(&plan.summary.scope)?,
                serde_json::to_string(&request.rules)?,
                target_parent_path.to_string_lossy(),
                serde_json::to_string(target_parent_identity)?,
                request.target.child_name,
                plan.summary.target_root,
                serde_json::to_string(protected_roots)?,
                serde_json::to_string(&plan.summary)?,
                plan.summary.snapshot_blake3,
                copy_plan_status_sql(&plan.summary.status),
                timestamp,
            ],
        )?;
        for item in &plan.items {
            let source_file_identity_json = serde_json::to_string(&item.source_file_identity)?;
            let source_root_identity_json = serde_json::to_string(&item.source_root_identity)?;
            transaction.execute(
                "INSERT INTO organization_plan_items_v2(
                    plan_id, ordinal, asset_id, library_id, source_root_path,
                    source_root_identity_json, source_path, source_relative_path,
                    source_file_identity_json, source_fingerprint_blake3,
                    source_size, source_modified_at, capture_time,
                    source_modified_filetime,
                    classification_revision, target_relative_path, target_path,
                    target_path_key, conflict_decision, item_status, variables_json,
                    issues_json, snapshot_json
                 ) VALUES(
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                    ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23
                 )",
                params![
                    plan.summary.plan_id,
                    item.ordinal,
                    item.asset_id,
                    item.library_id,
                    item.source_root_path,
                    source_root_identity_json,
                    item.source_path,
                    item.source_relative_path,
                    source_file_identity_json,
                    item.source_fingerprint_blake3,
                    item.source_size,
                    item.source_modified_at,
                    item.capture_time,
                    item.source_modified_filetime,
                    item.classification_revision,
                    item.target_relative_path,
                    item.target_path,
                    identity_key(Path::new(&item.target_path)),
                    item.issues
                        .iter()
                        .find(|issue| issue.code == "target_conflict")
                        .map(|issue| issue.code.as_str())
                        .unwrap_or("none"),
                    copy_item_status_sql(&item.status),
                    "{}",
                    serde_json::to_string(&item.issues)?,
                    serde_json::to_string(item)?,
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn read_organization_plan_v2(
        &self,
        plan_id: &str,
        item_page: u32,
        item_page_size: u32,
    ) -> AppResult<OrganizationPlanV2> {
        let connection = self.open()?;
        let head: Option<(String, String, i64)> = connection
            .query_row(
                "SELECT summary_json, status,
                        (SELECT COUNT(*) FROM organization_plan_items_v2 i WHERE i.plan_id=p.id)
                 FROM organization_plans_v2 p WHERE p.id=?1",
                [plan_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let Some((summary_json, status, item_total)) = head else {
            return Err(AppError::NotFound(format!("organization plan {plan_id}")));
        };
        let mut summary: OrganizationPlanSummaryV2 = serde_json::from_str(&summary_json)?;
        summary.status = copy_plan_status_from_sql(&status)?;
        let item_page = item_page.max(1);
        let item_page_size = item_page_size.clamp(1, 500);
        let offset = i64::from(item_page.saturating_sub(1)) * i64::from(item_page_size);
        let mut statement = connection.prepare(
            "SELECT snapshot_json, source_file_identity_json, source_root_identity_json,
                    source_modified_filetime
             FROM organization_plan_items_v2 WHERE plan_id=?1
             ORDER BY ordinal LIMIT ?2 OFFSET ?3",
        )?;
        let raw = statement
            .query_map(params![plan_id, item_page_size, offset], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut items = Vec::with_capacity(raw.len());
        for (
            snapshot_json,
            source_file_identity_json,
            source_root_identity_json,
            source_modified_filetime,
        ) in raw
        {
            let mut item: OrganizationPlanItemV2 = serde_json::from_str(&snapshot_json)?;
            item.source_file_identity = serde_json::from_str(&source_file_identity_json)?;
            item.source_root_identity = serde_json::from_str(&source_root_identity_json)?;
            item.source_modified_filetime = u64::try_from(source_modified_filetime)
                .map_err(|_| AppError::InvalidArgument("negative source FILETIME".into()))?;
            items.push(item);
        }
        Ok(OrganizationPlanV2 {
            summary,
            items,
            item_total: item_total.max(0) as u64,
            item_page,
            item_page_size,
        })
    }

    pub fn list_recent_organization_plans_v2(
        &self,
        limit: u32,
    ) -> AppResult<Vec<RecentOrganizationPlanV2>> {
        let connection = self.open()?;
        let mut statement = connection.prepare(
            "SELECT id, summary_json, status FROM organization_plans_v2
             ORDER BY created_at DESC, id DESC LIMIT ?1",
        )?;
        let raw = statement
            .query_map([limit.clamp(1, 100)], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        raw.into_iter()
            .map(|(plan_id, summary_json, status)| {
                let summary: OrganizationPlanSummaryV2 = serde_json::from_str(&summary_json)?;
                Ok(RecentOrganizationPlanV2 {
                    plan_id,
                    revision: summary.revision,
                    status: copy_plan_status_from_sql(&status)?,
                    target_root: summary.target_root,
                    matched_count: summary.matched_count,
                    eligible_count: summary.eligible_count,
                    blocked_count: summary.blocked_count,
                    created_at: summary.created_at,
                })
            })
            .collect()
    }

    pub fn copy_export_plan_binding(
        &self,
        plan_id: &str,
    ) -> AppResult<Option<CopyExportPlanBinding>> {
        let connection = self.open()?;
        connection
            .query_row(
                "SELECT target_parent_path, target_parent_identity_json,
                        target_child_name, protected_roots_json
                 FROM organization_plans_v2 WHERE id=?1",
                [plan_id],
                |row| {
                    let parent_path: String = row.get(0)?;
                    let parent_identity_json: String = row.get(1)?;
                    let child_name: String = row.get(2)?;
                    let protected_roots_json: String = row.get(3)?;
                    Ok((
                        parent_path,
                        parent_identity_json,
                        child_name,
                        protected_roots_json,
                    ))
                },
            )
            .optional()?
            .map(|(parent_path, identity_json, child_name, roots_json)| {
                Ok(CopyExportPlanBinding {
                    target_parent_path: PathBuf::from(parent_path),
                    target_parent_identity: serde_json::from_str(&identity_json)?,
                    target_child_name: child_name,
                    protected_roots: serde_json::from_str(&roots_json)?,
                })
            })
            .transpose()
    }

    fn ensure_organization_scope_is_single_source(
        &self,
        library_id: i64,
        filter: &AssetFilter,
    ) -> AppResult<()> {
        let connection = self.open()?;
        if let Some(collection_id) = filter.collection_id {
            let has_external_asset: bool = connection.query_row(
                "WITH RECURSIVE library_scope(library_id) AS (
                     SELECT id FROM libraries WHERE id=?2
                     UNION
                     SELECT child.id
                     FROM libraries child
                     JOIN library_scope scope
                       ON child.parent_library_id=scope.library_id
                      AND child.parent_relation='source'
                 ), collection_scope(collection_id) AS (
                     SELECT id FROM collections WHERE id=?1
                     UNION
                     SELECT child.id
                     FROM collections child
                     JOIN collection_scope parent
                       ON child.parent_collection_id=parent.collection_id
                 )
                 SELECT EXISTS(
                     SELECT 1
                     FROM collection_assets membership
                     JOIN collection_scope scope
                       ON scope.collection_id=membership.collection_id
                     JOIN assets asset ON asset.id=membership.asset_id
                     WHERE asset.library_id NOT IN (SELECT library_id FROM library_scope)
                 )",
                params![collection_id, library_id],
                |row| row.get(0),
            )?;
            if has_external_asset {
                return Err(AppError::InvalidArgument(
                    "cannot organize a collection spanning multiple Sources".into(),
                ));
            }
        }
        if filter.favorite_only {
            let has_external_asset: bool = connection.query_row(
                "WITH RECURSIVE library_scope(library_id) AS (
                     SELECT id FROM libraries WHERE id=?1
                     UNION
                     SELECT child.id
                     FROM libraries child
                     JOIN library_scope scope
                       ON child.parent_library_id=scope.library_id
                      AND child.parent_relation='source'
                 )
                 SELECT EXISTS(
                     SELECT 1
                     FROM collection_assets membership
                     JOIN collections favorite
                       ON favorite.id=membership.collection_id
                      AND favorite.system_key='default_favorites'
                     JOIN assets asset ON asset.id=membership.asset_id
                     WHERE asset.library_id NOT IN (SELECT library_id FROM library_scope)
                 )",
                [library_id],
                |row| row.get(0),
            )?;
            if has_external_asset {
                return Err(AppError::InvalidArgument(
                    "cannot organize default favorites spanning multiple Sources".into(),
                ));
            }
        }
        Ok(())
    }

    fn query_assets_full(&self, query: &AssetQuery) -> AppResult<FullAssetPage> {
        self.query_assets_full_for_group(query, None)
    }

    fn query_assets_full_for_group(
        &self,
        query: &AssetQuery,
        group: Option<(AssetGroupBy, &str)>,
    ) -> AppResult<FullAssetPage> {
        self.query_assets_full_with_constraints(query, group, None)
    }

    fn query_assets_full_for_asset(
        &self,
        query: &AssetQuery,
        asset_id: i64,
    ) -> AppResult<FullAssetPage> {
        self.query_assets_full_with_constraints(query, None, Some(asset_id))
    }

    fn query_assets_full_with_constraints(
        &self,
        query: &AssetQuery,
        group: Option<(AssetGroupBy, &str)>,
        asset_id: Option<i64>,
    ) -> AppResult<FullAssetPage> {
        validate_asset_query(query)?;
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let result =
            Self::query_assets_full_with_constraints_on(&transaction, query, group, asset_id)?;
        transaction.commit()?;
        Ok(result)
    }

    fn query_assets_full_with_constraints_on(
        connection: &Connection,
        query: &AssetQuery,
        group: Option<(AssetGroupBy, &str)>,
        asset_id: Option<i64>,
    ) -> AppResult<FullAssetPage> {
        validate_asset_query(query)?;
        let page_size = query.page_size.clamp(1, 500);
        let page = query.page.max(1);
        let offset = i64::from(page.saturating_sub(1)) * i64::from(page_size);
        let (where_sql, values) = asset_filter_sql(query);
        let (sql_prefix, page_where, count_sql, count_values, cte_values, constraint_values) =
            match (group, asset_id) {
                (Some(_), Some(_)) => {
                    return Err(AppError::InvalidArgument(
                        "asset query cannot combine group and asset constraints".into(),
                    ));
                }
                (Some((group_by, group_key)), None) => {
                    let (ctes, cte_values) = asset_group_ctes(query, group_by);
                    let mut count_values = cte_values.clone();
                    count_values.push(Value::Text(group_key.to_owned()));
                    (
                        format!("WITH {ctes} "),
                        "a.id IN (SELECT asset_id FROM group_values WHERE group_key=?)".to_owned(),
                        format!(
                            "WITH {ctes}
                         SELECT COUNT(DISTINCT asset_id) FROM group_values WHERE group_key=?"
                        ),
                        count_values,
                        cte_values,
                        Vec::new(),
                    )
                }
                (None, Some(asset_id)) => {
                    let page_where = format!("({where_sql}) AND a.id=?");
                    let mut count_values = values.clone();
                    count_values.push(Value::Integer(asset_id));
                    let page_values = vec![Value::Integer(asset_id)];
                    (
                        String::new(),
                        page_where.clone(),
                        asset_count_sql(&page_where, &query.filter),
                        count_values,
                        Vec::new(),
                        page_values,
                    )
                }
                (None, None) => (
                    String::new(),
                    where_sql.clone(),
                    asset_count_sql(&where_sql, &query.filter),
                    values.clone(),
                    Vec::new(),
                    Vec::new(),
                ),
            };
        let total =
            connection.query_row(&count_sql, params_from_iter(count_values.iter()), |row| {
                row.get(0)
            })?;
        let ordering = query
            .sort
            .order_by_sql(query.direction, query.sort_color.unwrap_or_default());
        let sql = format!(
            "{sql_prefix}SELECT a.id, a.library_id, a.absolute_path, a.relative_path, a.file_name,
                    a.extension, a.file_size, a.modified_at, a.width, a.height,
                    a.orientation, a.capture_time, a.camera_make, a.camera_model,
                    a.lens_model, a.exposure_time, a.aperture, a.iso, a.focal_length,
                    a.file_status, a.scan_status, a.analysis_status, a.error_message, t.status,
                    tf.brightness_mean, tf.contrast, tf.tone_label,
                    cf.saturation_mean, cf.chroma_mean, cf.saturation_label, cf.dominant_color_rgb,
                    cf.dominant_color_category, cf.neutral_ratio, cf.dominant_color_coverage,
                    a.semantic_status, a.semantic_error,
                    a.semantic_analyzed_at, a.rating, a.color_label, cf.dominant_colors_json,
                    a.is_favorite
             FROM assets a
             LEFT JOIN thumbnails t ON t.asset_id=a.id AND t.spec=?
             LEFT JOIN tone_features tf ON tf.asset_id=a.id
             LEFT JOIN color_features cf ON cf.asset_id=a.id
             WHERE {page_where}
             ORDER BY {ordering}, a.file_name COLLATE NOCASE ASC, a.id ASC
             LIMIT ? OFFSET ?",
        );
        let mut query_values = vec![Value::Text(crate::imaging::THUMBNAIL_SPEC.into())];
        if group.is_some() {
            query_values = cte_values;
            query_values.push(Value::Text(crate::imaging::THUMBNAIL_SPEC.into()));
            query_values.push(Value::Text(
                group.map(|(_, key)| key).unwrap_or_default().into(),
            ));
        } else {
            query_values.extend(values);
            query_values.extend(constraint_values);
        }
        query_values.push(Value::Integer(i64::from(page_size)));
        query_values.push(Value::Integer(offset));
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(params_from_iter(query_values.iter()), |row| {
            let width: Option<i64> = row.get(8)?;
            let height: Option<i64> = row.get(9)?;
            let orientation: Option<i64> = row.get(10)?;
            let thumbnail_status: Option<String> = row.get(23)?;
            Ok(AssetListItem {
                id: row.get(0)?,
                library_id: row.get(1)?,
                absolute_path: row.get(2)?,
                relative_path: row.get(3)?,
                file_name: row.get(4)?,
                extension: row.get(5)?,
                file_size: row.get(6)?,
                modified_at: row.get(7)?,
                width: width.map(|value| value as u32),
                height: height.map(|value| value as u32),
                orientation: orientation.map(|value| value as u32),
                capture_time: row.get(11)?,
                camera_make: row.get(12)?,
                camera_model: row.get(13)?,
                lens_model: row.get(14)?,
                exposure_time: row.get(15)?,
                aperture: row.get(16)?,
                iso: row.get(17)?,
                focal_length: row.get(18)?,
                file_status: row.get(19)?,
                scan_status: row.get(20)?,
                analysis_status: row.get(21)?,
                error_message: row.get(22)?,
                thumbnail_available: thumbnail_status.as_deref() == Some("ready"),
                brightness: row.get(24)?,
                contrast: row.get(25)?,
                tone_label: row.get(26)?,
                saturation: row.get(27)?,
                chroma: row.get(28)?,
                saturation_label: row.get(29)?,
                dominant_color: row.get(30)?,
                dominant_color_category: row.get(31)?,
                color_palette: parse_color_palette(row.get(39)?),
                neutral_ratio: row.get(32)?,
                dominant_color_coverage: row.get(33)?,
                semantic_status: row.get(34)?,
                semantic_error: row.get(35)?,
                semantic_analyzed_at: row.get(36)?,
                rating: row.get(37)?,
                color_label: row.get(38)?,
                is_favorite: row.get(40)?,
                semantic_labels: Vec::new(),
                classification: EffectiveClassification::default(),
            })
        })?;
        let mut items = rows.collect::<Result<Vec<_>, _>>()?;
        let asset_ids = items.iter().map(|item| item.id).collect::<Vec<_>>();
        let mut labels_by_asset = semantic_labels_for_assets(connection, &asset_ids)?;
        let mut manual_by_asset = manual_classifications_for_assets(connection, &asset_ids)?;
        let revisions_by_asset = classification_revisions_for_assets(connection, &asset_ids)?;
        let mut auto_primary_by_asset = auto_primary_categories_for_assets(connection, &asset_ids)?;
        for item in &mut items {
            item.semantic_labels = labels_by_asset.remove(&item.id).unwrap_or_default();
            let semantic_labels = item.semantic_labels.clone();
            let revision = revisions_by_asset
                .get(&item.id)
                .copied()
                .unwrap_or_default();
            let manual = manual_by_asset.remove(&item.id).unwrap_or_default();
            let auto_primary = auto_primary_by_asset.remove(&item.id).flatten();
            item.classification = resolve_effective_classification(
                item,
                revision,
                &semantic_labels,
                manual,
                auto_primary,
            );
            apply_effective_fields(item);
        }
        Ok(FullAssetPage {
            items,
            total,
            page: page.max(1),
            page_size,
        })
    }

    /// Load the complete source set for an organization preview through the same
    /// SQLite filter used by the browsing grid. Pagination is intentionally
    /// hidden from the planner so a preview can never silently omit matching
    /// files. Selection is applied after the database query, still inside the
    /// repository boundary rather than in the frontend.
    pub fn list_assets_for_organization(
        &self,
        library_id: i64,
        filter: &AssetFilter,
        selected_asset_ids: Option<&[i64]>,
    ) -> AppResult<Vec<AssetListItem>> {
        self.ensure_organization_scope_is_single_source(library_id, filter)?;
        let mut page = 1;
        let mut items = Vec::new();
        loop {
            let query = legacy_asset_query(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                page,
                500,
                filter,
            );
            let result = self.query_assets_full(&query)?;
            let reached_end = result.items.len() < result.page_size as usize;
            items.extend(result.items);
            if reached_end || items.len() as i64 >= result.total {
                break;
            }
            page += 1;
        }
        if let Some(selected) = selected_asset_ids {
            let selected: std::collections::HashSet<i64> = selected.iter().copied().collect();
            items.retain(|item| selected.contains(&item.id));
        }
        Ok(items)
    }

    pub fn save_organization_plan(&self, plan: &OrganizationPlan) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let timestamp = now();
        let scope_json = serde_json::to_string(&plan.summary.scope)?;
        let rules_json = serde_json::to_string(&plan.summary.rules)?;
        let summary_json = serde_json::to_string(&plan.summary)?;
        transaction.execute(
            "INSERT OR REPLACE INTO organization_plans(
                id, library_id, target_root, scope_json, rules_json, summary_json,
                status, created_at, updated_at
             ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, COALESCE(
                (SELECT created_at FROM organization_plans WHERE id=?1), ?8
             ), ?8)",
            params![
                plan.summary.plan_id,
                plan.summary.library_id,
                plan.summary.target_root,
                scope_json,
                rules_json,
                summary_json,
                plan.summary.status,
                timestamp,
            ],
        )?;
        transaction.execute(
            "DELETE FROM organization_plan_items WHERE plan_id=?1",
            [&plan.summary.plan_id],
        )?;
        for item in &plan.items {
            transaction.execute(
                "INSERT INTO organization_plan_items(
                    plan_id, asset_id, source_fingerprint, target_relative_path,
                    file_size, ordinal, status
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    plan.summary.plan_id,
                    item.asset_id,
                    item.source_fingerprint,
                    item.target_relative_path,
                    i64::try_from(item.file_size).unwrap_or(i64::MAX),
                    item.ordinal,
                    serde_json::to_string(&item.status)?
                        .trim_matches('"')
                        .to_string(),
                ],
            )?;
            let item_id = transaction.last_insert_rowid();
            for issue in &item.issues {
                transaction.execute(
                    "INSERT INTO organization_plan_issues(
                        plan_id, item_id, code, severity, source_path, target_path, detail
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        plan.summary.plan_id,
                        item_id,
                        issue.code,
                        serde_json::to_string(&issue.severity)?
                            .trim_matches('"')
                            .to_string(),
                        issue.source_path,
                        issue.target_path,
                        issue.detail,
                    ],
                )?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn get_organization_plan(
        &self,
        plan_id: &str,
    ) -> AppResult<Option<OrganizationPlanRecord>> {
        let connection = self.open()?;
        connection
            .query_row(
                "SELECT id, library_id, target_root, scope_json, rules_json,
                        summary_json, created_at, updated_at
                 FROM organization_plans WHERE id=?1",
                [plan_id],
                |row| {
                    let scope_json: String = row.get(3)?;
                    let rules_json: String = row.get(4)?;
                    let summary_json: String = row.get(5)?;
                    Ok(OrganizationPlanRecord {
                        plan_id: row.get(0)?,
                        library_id: row.get(1)?,
                        target_root: row.get(2)?,
                        scope: serde_json::from_str(&scope_json).map_err(|error| {
                            rusqlite::Error::FromSqlConversionFailure(
                                3,
                                rusqlite::types::Type::Text,
                                Box::new(error),
                            )
                        })?,
                        rules: serde_json::from_str(&rules_json).map_err(|error| {
                            rusqlite::Error::FromSqlConversionFailure(
                                4,
                                rusqlite::types::Type::Text,
                                Box::new(error),
                            )
                        })?,
                        summary: serde_json::from_str(&summary_json).map_err(|error| {
                            rusqlite::Error::FromSqlConversionFailure(
                                5,
                                rusqlite::types::Type::Text,
                                Box::new(error),
                            )
                        })?,
                        created_at: row.get(6)?,
                        updated_at: row.get(7)?,
                    })
                },
            )
            .optional()
            .map_err(AppError::from)
    }

    pub fn list_organization_issues(&self, plan_id: &str) -> AppResult<Vec<OrganizationIssue>> {
        let connection = self.open()?;
        let mut statement = connection.prepare(
            "SELECT code, severity, source_path, target_path, detail
             FROM organization_plan_issues
             WHERE plan_id=?1
             ORDER BY id ASC",
        )?;
        let rows = statement.query_map([plan_id], |row| {
            let severity: String = row.get(1)?;
            let severity = match severity.as_str() {
                "warning" => OrganizationIssueSeverity::Warning,
                _ => OrganizationIssueSeverity::Error,
            };
            Ok(OrganizationIssue {
                code: row.get(0)?,
                severity,
                source_path: row.get(2)?,
                target_path: row.get(3)?,
                detail: row.get(4)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    pub fn delete_organization_plan(&self, plan_id: &str) -> AppResult<()> {
        let connection = self.open()?;
        connection.execute("DELETE FROM organization_plans WHERE id=?1", [plan_id])?;
        Ok(())
    }

    pub fn list_library_folders(&self, library_id: i64) -> AppResult<Vec<FolderSummary>> {
        let connection = self.open()?;
        let mut statement = connection.prepare(
            "WITH RECURSIVE library_scope(library_id) AS (
                 SELECT id FROM libraries WHERE id=?1
                 UNION
                 SELECT child.id
                 FROM libraries child
                 JOIN library_scope scope ON child.parent_library_id = scope.library_id
                     AND child.parent_relation='source'
             )
             SELECT a.relative_path FROM assets a
              WHERE a.library_id IN (SELECT library_id FROM library_scope)
               AND a.file_status='present'
             ORDER BY relative_path COLLATE NOCASE",
        )?;
        let paths = statement
            .query_map([library_id], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        let mut counts = std::collections::BTreeMap::<String, i64>::new();
        for path in paths {
            let parent = Path::new(&path)
                .parent()
                .map(|value| value.to_string_lossy().into_owned())
                .filter(|value| value != ".")
                .unwrap_or_default();
            if parent.is_empty() {
                continue;
            }
            let mut current = PathBuf::from(parent);
            loop {
                let relative = current.to_string_lossy().into_owned();
                *counts.entry(relative).or_default() += 1;
                if !current.pop() {
                    break;
                }
            }
        }
        Ok(counts
            .into_iter()
            .map(|(relative_path, asset_count)| FolderSummary {
                relative_path,
                asset_count,
            })
            .collect())
    }

    pub fn list_semantic_groups(&self, library_id: i64) -> AppResult<Vec<SemanticGroupSummary>> {
        let connection = self.open()?;
        let subject_version_compatibility = subject_version_compatibility_sql("sar");
        let mut statement = connection.prepare(&format!(
            "WITH RECURSIVE library_scope(library_id) AS (
                 SELECT id FROM libraries WHERE id=?1
                 UNION
                 SELECT child.id
                 FROM libraries child
                 JOIN library_scope scope ON child.parent_library_id = scope.library_id
                     AND child.parent_relation='source'
             )
             SELECT a.id, EXISTS(
                 SELECT 1 FROM subject_analysis_runs sar
                 WHERE sar.asset_id=a.id AND sar.source_fingerprint=a.fingerprint
                   AND sar.model_name={subject_model_name}
                   AND sar.model_version={subject_model_version}
                   AND {subject_version_compatibility}
                   AND sar.status='completed'
             )
             FROM assets a
             WHERE a.library_id IN (SELECT library_id FROM library_scope)
               AND a.file_status='present'
             ORDER BY a.id ASC",
            subject_model_name = sql_literal(SUBJECT_MODEL_NAME),
            subject_model_version = sql_literal(SUBJECT_MODEL_VERSION),
            subject_version_compatibility = subject_version_compatibility,
        ))?;
        let asset_ids = statement
            .query_map([library_id], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, bool>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(statement);

        // Everything the grouping needs is loaded in bulk. The previous
        // implementation issued roughly six queries per asset (two of them
        // compiling a very large SQL string), which took 48s on a 27k-asset
        // library and blocked the sidebar tree that shares this call.
        let ids = asset_ids
            .iter()
            .map(|(asset_id, _)| *asset_id)
            .collect::<Vec<_>>();
        let inputs_by_asset = classification_inputs_for_assets(&connection, &ids)?;
        let mut labels_by_asset = HashMap::<i64, Vec<SemanticLabelResult>>::new();
        let mut manual_by_asset = HashMap::<i64, ManualClassification>::new();
        let mut auto_primary_by_asset = HashMap::<i64, Option<String>>::new();
        let mut revisions_by_asset = HashMap::<i64, i64>::new();
        for batch in ids.chunks(SQLITE_IN_QUERY_BATCH_SIZE) {
            labels_by_asset.extend(semantic_labels_for_assets(&connection, batch)?);
            manual_by_asset.extend(manual_classifications_for_assets(&connection, batch)?);
            auto_primary_by_asset.extend(auto_primary_categories_for_assets(&connection, batch)?);
            revisions_by_asset.extend(classification_revisions_for_assets(&connection, batch)?);
        }

        let mut groups = HashMap::<String, (String, String, i64)>::new();
        for (asset_id, subject_analysis_completed) in asset_ids {
            let Some(inputs) = inputs_by_asset.get(&asset_id) else {
                continue;
            };
            let semantic_labels = labels_by_asset
                .get(&asset_id)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let classification = resolve_effective_classification_from(
                inputs,
                revisions_by_asset
                    .get(&asset_id)
                    .copied()
                    .unwrap_or_default(),
                semantic_labels,
                manual_by_asset.get(&asset_id).cloned().unwrap_or_default(),
                auto_primary_by_asset.get(&asset_id).cloned().flatten(),
            );
            let mut add_group = |label_id: String, group_hint: &'static str| {
                let label = semantic_labels
                    .iter()
                    .find(|label| label.label_id == label_id);
                let display_name = if label_id == SUBJECT_UNKNOWN_FILTER_ID {
                    "未知".to_owned()
                } else {
                    label
                        .map(|label| label.display_name.clone())
                        .or_else(|| known_display_name_for_label_id(&label_id).map(str::to_owned))
                        .unwrap_or_else(|| label_id.clone())
                };
                let category_group = label
                    .map(|label| label.category_group.clone())
                    .unwrap_or_else(|| group_hint.to_owned());
                let entry = groups
                    .entry(label_id)
                    .or_insert((display_name, category_group, 0));
                entry.2 += 1;
            };
            if let Some(label_id) = classification.primary_category.effective.clone() {
                add_group(label_id, "scene");
            }
            let effective_subject_tags = classification
                .auxiliary_tags
                .effective
                .iter()
                .map(|tag_id| {
                    if tag_id == "potted_plant" {
                        "plant".to_owned()
                    } else {
                        tag_id.clone()
                    }
                })
                .collect::<HashSet<_>>();
            for tag_id in &effective_subject_tags {
                add_group(tag_id.clone(), "subject");
            }
            if subject_analysis_completed && effective_subject_tags.is_empty() {
                add_group(SUBJECT_UNKNOWN_FILTER_ID.to_owned(), "subject");
            }
        }
        let mut result = groups
            .into_iter()
            .map(
                |(label_id, (display_name, category_group, asset_count))| SemanticGroupSummary {
                    label_id,
                    display_name,
                    category_group,
                    asset_count,
                },
            )
            .collect::<Vec<_>>();
        result.sort_by(|left, right| {
            right
                .asset_count
                .cmp(&left.asset_count)
                .then_with(|| left.label_id.cmp(&right.label_id))
        });
        Ok(result)
    }

    pub fn register_semantic_model(
        &self,
        model_path: &Path,
        tokenizer_path: &Path,
    ) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        transaction.execute("UPDATE semantic_models SET is_active=0", [])?;
        transaction.execute(
            "INSERT INTO semantic_models(
                name, version, analysis_version, license, source_url, model_sha256,
                tokenizer_sha256, model_path, tokenizer_path, execution_backend,
                installed_at, is_active
             ) VALUES(?1, ?2, ?3, 'MIT', ?4, ?5, ?6, ?7, ?8, 'cpu', ?9, 1)
             ON CONFLICT(name, version, analysis_version) DO UPDATE SET
                model_path=excluded.model_path, tokenizer_path=excluded.tokenizer_path,
                model_sha256=excluded.model_sha256, tokenizer_sha256=excluded.tokenizer_sha256,
                execution_backend='cpu', installed_at=excluded.installed_at, is_active=1",
            params![
                MODEL_NAME,
                MODEL_VERSION,
                SEMANTIC_ANALYSIS_VERSION,
                "https://github.com/CSAILVision/places365",
                crate::semantic::MODEL_SHA256,
                crate::semantic::TOKENIZER_SHA256,
                model_path.to_string_lossy().into_owned(),
                tokenizer_path.to_string_lossy().into_owned(),
                now(),
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn register_active_semantic_model(
        &self,
        metadata: &ModelMetadata,
        model_path: &Path,
        tokenizer_path: &Path,
        source_url: &str,
        execution_backend: ExecutionBackend,
    ) -> AppResult<()> {
        let tokenizer_sha256 = sha256_file(tokenizer_path)?;
        let model_sha256 = metadata
            .model_sha256
            .clone()
            .unwrap_or_else(|| String::from("unknown"));
        let license = metadata
            .license
            .clone()
            .unwrap_or_else(|| String::from("unknown"));
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        transaction.execute("UPDATE semantic_models SET is_active=0", [])?;
        transaction.execute(
            "INSERT INTO semantic_models(
                name, version, analysis_version, license, source_url, model_sha256,
                tokenizer_sha256, model_path, tokenizer_path, execution_backend,
                installed_at, is_active
             ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 1)
             ON CONFLICT(name, version, analysis_version) DO UPDATE SET
                license=excluded.license, source_url=excluded.source_url,
                model_path=excluded.model_path, tokenizer_path=excluded.tokenizer_path,
                model_sha256=excluded.model_sha256, tokenizer_sha256=excluded.tokenizer_sha256,
                execution_backend=excluded.execution_backend, installed_at=excluded.installed_at, is_active=1",
            params![
                metadata.name,
                metadata.version,
                metadata.analysis_version,
                license,
                source_url,
                model_sha256,
                tokenizer_sha256,
                model_path.to_string_lossy().into_owned(),
                tokenizer_path.to_string_lossy().into_owned(),
                execution_backend.id(),
                now(),
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn active_semantic_model_key(&self) -> AppResult<Option<(String, String, String, String)>> {
        let connection = self.open()?;
        connection
            .query_row(
                "SELECT name, version, analysis_version, execution_backend
                 FROM semantic_models
                 WHERE is_active=1
                 ORDER BY id DESC
                 LIMIT 1",
                [],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<String>>(3)?
                            .unwrap_or_else(|| "cpu".into()),
                    ))
                },
            )
            .optional()
            .map_err(AppError::from)
    }

    pub fn create_semantic_job(
        &self,
        job_id: &str,
        library_id: i64,
        force: bool,
        only_asset_id: Option<i64>,
    ) -> AppResult<Vec<SemanticAssetCandidate>> {
        let semantic_model = default_semantic_model_metadata();
        self.create_semantic_job_with_semantic_model(
            job_id,
            library_id,
            force,
            only_asset_id,
            &semantic_model,
            None,
        )
    }

    pub fn create_semantic_job_with_models(
        &self,
        job_id: &str,
        library_id: i64,
        force: bool,
        only_asset_id: Option<i64>,
        subject_model: Option<&ModelMetadata>,
    ) -> AppResult<Vec<SemanticAssetCandidate>> {
        let semantic_model = default_semantic_model_metadata();
        self.create_semantic_job_with_semantic_model(
            job_id,
            library_id,
            force,
            only_asset_id,
            &semantic_model,
            subject_model,
        )
    }

    pub fn create_semantic_job_with_semantic_model(
        &self,
        job_id: &str,
        library_id: i64,
        force: bool,
        only_asset_id: Option<i64>,
        semantic_model: &ModelMetadata,
        subject_model: Option<&ModelMetadata>,
    ) -> AppResult<Vec<SemanticAssetCandidate>> {
        self.create_semantic_job_with_ids(
            job_id,
            library_id,
            force,
            only_asset_id,
            None,
            semantic_model,
            subject_model,
        )
    }

    pub fn create_semantic_job_for_assets(
        &self,
        job_id: &str,
        library_id: i64,
        asset_ids: &[i64],
    ) -> AppResult<Vec<SemanticAssetCandidate>> {
        let semantic_model = default_semantic_model_metadata();
        self.create_semantic_job_for_assets_with_semantic_model(
            job_id,
            library_id,
            asset_ids,
            &semantic_model,
            None,
        )
    }

    pub fn create_semantic_job_for_assets_with_model(
        &self,
        job_id: &str,
        library_id: i64,
        asset_ids: &[i64],
        subject_model: Option<&ModelMetadata>,
    ) -> AppResult<Vec<SemanticAssetCandidate>> {
        let semantic_model = default_semantic_model_metadata();
        self.create_semantic_job_for_assets_with_semantic_model(
            job_id,
            library_id,
            asset_ids,
            &semantic_model,
            subject_model,
        )
    }

    pub fn create_semantic_job_for_assets_with_semantic_model(
        &self,
        job_id: &str,
        library_id: i64,
        asset_ids: &[i64],
        semantic_model: &ModelMetadata,
        subject_model: Option<&ModelMetadata>,
    ) -> AppResult<Vec<SemanticAssetCandidate>> {
        self.create_semantic_job_with_ids(
            job_id,
            library_id,
            false,
            None,
            Some(asset_ids),
            semantic_model,
            subject_model,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn create_semantic_job_with_ids(
        &self,
        job_id: &str,
        library_id: i64,
        force: bool,
        only_asset_id: Option<i64>,
        only_asset_ids: Option<&[i64]>,
        semantic_model: &ModelMetadata,
        subject_model: Option<&ModelMetadata>,
    ) -> AppResult<Vec<SemanticAssetCandidate>> {
        let mut connection = self.open()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let thumbnail_spec = sql_literal(crate::imaging::THUMBNAIL_SPEC);
        let mut sql = format!(
            "SELECT a.id, a.absolute_path, a.fingerprint, t.cache_path
             FROM assets a
             JOIN thumbnails t
               ON t.asset_id=a.id AND t.spec={thumbnail_spec} AND t.status='ready'
              AND t.source_modified_at=a.modified_at AND t.source_size=a.file_size
              WHERE a.library_id IN (
                 WITH RECURSIVE library_scope(library_id) AS (
                     SELECT id FROM libraries WHERE id=?1
                     UNION
                     SELECT child.id FROM libraries child
                      JOIN library_scope scope ON child.parent_library_id=scope.library_id
                          AND child.parent_relation='source'
                  )
                 SELECT library_id FROM library_scope
             )
               AND a.file_status='present' AND a.analysis_status='completed'",
        );
        let mut values = vec![Value::Integer(library_id)];
        if let Some(asset_ids) = only_asset_ids {
            if asset_ids.is_empty() {
                sql.push_str(" AND 0=1");
            } else {
                sql.push_str(&format!(" AND a.id IN ({})", placeholders(asset_ids.len())));
                values.extend(asset_ids.iter().copied().map(Value::Integer));
            }
        } else if let Some(asset_id) = only_asset_id {
            sql.push_str(" AND a.id=?");
            values.push(Value::Integer(asset_id));
        }
        if !force {
            let scene_not_exists = "NOT EXISTS(
                    SELECT 1 FROM semantic_embeddings se
                    WHERE se.asset_id=a.id AND se.source_fingerprint=a.fingerprint
                      AND se.model_name=? AND se.model_version=? AND se.analysis_version=?
                      AND se.taxonomy_version=?
                 )";
            if subject_model.is_some() {
                sql.push_str(&format!(
                    " AND ({scene_not_exists} OR NOT EXISTS(
                        SELECT 1 FROM subject_analysis_runs sar
                        WHERE sar.asset_id=a.id AND sar.source_fingerprint=a.fingerprint
                          AND sar.status='completed'
                          AND sar.model_name=? AND sar.model_version=?
                          AND sar.analysis_version=? AND sar.taxonomy_version=?
                    ))"
                ));
            } else {
                sql.push_str(&format!(" AND {scene_not_exists}"));
            }
            values.push(Value::Text(semantic_model.name.clone()));
            values.push(Value::Text(semantic_model.version.clone()));
            values.push(Value::Text(semantic_model.analysis_version.clone()));
            values.push(Value::Text(TAXONOMY_VERSION.into()));
            if let Some(subject_model) = subject_model {
                values.push(Value::Text(subject_model.name.clone()));
                values.push(Value::Text(subject_model.version.clone()));
                values.push(Value::Text(subject_model.analysis_version.clone()));
                values.push(Value::Text(SUBJECT_TAXONOMY_VERSION.into()));
            }
        }
        sql.push_str(" ORDER BY a.id ASC");
        let candidates = {
            let mut statement = transaction.prepare(&sql)?;
            statement
                .query_map(params_from_iter(values.iter()), |row| {
                    let absolute_path = PathBuf::from(row.get::<_, String>(1)?);
                    Ok(SemanticAssetCandidate {
                        id: row.get(0)?,
                        absolute_path: absolute_path.clone(),
                        analysis_path: PathBuf::from(row.get::<_, String>(3)?),
                        fingerprint: row.get(2)?,
                        model_name: semantic_model.name.clone(),
                        model_version: semantic_model.version.clone(),
                        analysis_version: semantic_model.analysis_version.clone(),
                        taxonomy_version: TAXONOMY_VERSION.into(),
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?
        };
        transaction.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS semantic_candidate_scope (
                 asset_id INTEGER PRIMARY KEY
             );
             DELETE FROM semantic_candidate_scope;",
        )?;
        {
            let mut insert_candidate =
                transaction.prepare("INSERT INTO semantic_candidate_scope(asset_id) VALUES(?1)")?;
            for candidate in &candidates {
                insert_candidate.execute([candidate.id])?;
            }
        }
        let active_job: Option<String> = transaction
            .query_row(
                "SELECT job.id FROM analysis_jobs job
                 JOIN analysis_job_items item ON item.job_id=job.id
                 JOIN semantic_candidate_scope candidate
                   ON candidate.asset_id=item.asset_id
                 WHERE job.job_type='semantic_classification'
                   AND job.status IN('queued', 'running', 'paused', 'cancelling')
                 ORDER BY job.created_at DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(active_job) = active_job {
            return Err(AppError::InvalidArgument(format!(
                "semantic job is already active: {active_job}"
            )));
        }
        let timestamp = now();
        transaction.execute(
            "INSERT INTO analysis_jobs(
                id, library_id, job_type, status, progress_current, progress_total,
                completed_count, failed_count, skipped_count, execution_backend,
                model_name, model_version, analysis_version, created_at, updated_at
             ) VALUES(?1, ?2, 'semantic_classification', 'queued', 0, ?3, 0, 0, 0,
                      'cpu', ?4, ?5, ?6, ?7, ?7)",
            params![
                job_id,
                library_id,
                candidates.len() as i64,
                semantic_model.name,
                semantic_model.version,
                semantic_model.analysis_version,
                timestamp,
            ],
        )?;
        for candidate in &candidates {
            transaction.execute(
                "INSERT INTO analysis_job_items(job_id, asset_id, source_fingerprint, status, attempts, updated_at)
                 VALUES(?1, ?2, ?3, 'queued', 0, ?4)",
                params![job_id, candidate.id, candidate.fingerprint, timestamp],
            )?;
        }
        let has_cached_result = has_semantic_result_for_current_source("assets");
        transaction.execute(
            &format!(
                "UPDATE assets SET
                    semantic_status=CASE
                        WHEN semantic_status='completed' AND {has_cached_result}
                        THEN 'completed' ELSE 'queued' END,
                    semantic_error=CASE
                        WHEN semantic_status='completed' AND {has_cached_result}
                        THEN semantic_error ELSE NULL END
                 WHERE id IN(
                    SELECT asset_id FROM analysis_job_items WHERE job_id=?1
                 )"
            ),
            [job_id],
        )?;
        transaction.commit()?;
        Ok(candidates)
    }

    pub fn set_semantic_job_status(&self, job_id: &str, status: &str) -> AppResult<()> {
        let _ = self.set_semantic_job_status_if_active(job_id, status)?;
        Ok(())
    }

    pub fn set_semantic_job_status_if_active(&self, job_id: &str, status: &str) -> AppResult<bool> {
        let connection = self.open()?;
        let changed = connection.execute(
            "UPDATE analysis_jobs SET status=?2, updated_at=?3
             WHERE id=?1 AND job_type='semantic_classification'
               AND status NOT IN ('completed', 'cancelled', 'failed')",
            params![job_id, status, now()],
        )?;
        Ok(changed > 0)
    }

    pub fn mark_semantic_item_running(&self, job_id: &str, asset_id: i64) -> AppResult<()> {
        self.mark_semantic_items_running(job_id, &[asset_id])
    }

    pub fn mark_semantic_items_running(&self, job_id: &str, asset_ids: &[i64]) -> AppResult<()> {
        if asset_ids.is_empty() {
            return Ok(());
        }
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let timestamp = now();
        let has_cached_result = has_semantic_result_for_current_source("assets");
        let update_asset_status = format!(
            "UPDATE assets SET
                semantic_status=CASE
                    WHEN semantic_status='completed' AND {has_cached_result}
                    THEN 'completed' ELSE 'running' END,
                semantic_error=CASE
                    WHEN semantic_status='completed' AND {has_cached_result}
                    THEN semantic_error ELSE NULL END
             WHERE id=?1"
        );
        for asset_id in asset_ids {
            transaction.execute(
                "UPDATE analysis_job_items SET status='running', attempts=attempts+1, updated_at=?3
                 WHERE job_id=?1 AND asset_id=?2",
                params![job_id, asset_id, timestamp],
            )?;
            transaction.execute(&update_asset_status, [asset_id])?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn save_semantic_result(
        &self,
        job_id: &str,
        candidate: &SemanticAssetCandidate,
        output: &SemanticAnalysisOutput,
    ) -> AppResult<bool> {
        let entries = [(candidate, output)];
        let (completed, _) = self.save_semantic_results(job_id, &entries)?;
        Ok(completed == 1)
    }

    pub fn save_semantic_results(
        &self,
        job_id: &str,
        entries: &[(&SemanticAssetCandidate, &SemanticAnalysisOutput)],
    ) -> AppResult<(usize, usize)> {
        if entries.is_empty() {
            return Ok((0, 0));
        }
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let mut completed = 0;
        let mut skipped = 0;

        for (candidate, output) in entries {
            let current_fingerprint: Option<String> = transaction
                .query_row(
                    "SELECT fingerprint FROM assets WHERE id=?1",
                    [candidate.id],
                    |row| row.get(0),
                )
                .optional()?;
            if current_fingerprint.as_deref() != Some(candidate.fingerprint.as_str()) {
                transaction.execute(
                    "UPDATE analysis_job_items SET status='skipped', error_message='source_changed', updated_at=?3
                     WHERE job_id=?1 AND asset_id=?2",
                    params![job_id, candidate.id, now()],
                )?;
                transaction.execute(
                    "UPDATE assets SET semantic_status='not_analyzed', semantic_error=NULL WHERE id=?1",
                    [candidate.id],
                )?;
                skipped += 1;
                continue;
            }
            transaction.execute(
                "DELETE FROM semantic_labels
                 WHERE asset_id=?1 AND model_name=?2 AND model_version=?3
                   AND analysis_version=?4 AND is_manual=0",
                params![
                    candidate.id,
                    &candidate.model_name,
                    &candidate.model_version,
                    &candidate.analysis_version
                ],
            )?;
            transaction.execute(
                "DELETE FROM semantic_evidence
                 WHERE asset_id=?1 AND model_name=?2 AND model_version=?3 AND analysis_version=?4",
                params![
                    candidate.id,
                    &candidate.model_name,
                    &candidate.model_version,
                    &candidate.analysis_version
                ],
            )?;
            let timestamp = now();
            for prediction in &output.predictions {
                transaction.execute(
                    "INSERT INTO semantic_labels(
                        asset_id, label, display_name, similarity, threshold, model_name, model_version,
                        analysis_version, taxonomy_version, category_group, source_fingerprint,
                        is_manual, is_primary, generated_at
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0, ?12, ?13)
                     ON CONFLICT(asset_id, label, model_name, model_version, analysis_version)
                     DO UPDATE SET display_name=excluded.display_name,
                                   similarity=excluded.similarity,
                                   threshold=excluded.threshold,
                                   taxonomy_version=excluded.taxonomy_version,
                                   category_group=excluded.category_group,
                                   source_fingerprint=excluded.source_fingerprint,
                                   is_primary=excluded.is_primary,
                                   generated_at=excluded.generated_at
                     WHERE semantic_labels.is_manual=0",
                    params![
                        candidate.id,
                        prediction.label_id,
                        prediction.display_name,
                        prediction.similarity,
                        prediction.threshold,
                        &candidate.model_name,
                        &candidate.model_version,
                        &candidate.analysis_version,
                        &candidate.taxonomy_version,
                        prediction.category_group,
                        candidate.fingerprint,
                        if prediction.is_primary { 1_i64 } else { 0_i64 },
                        timestamp,
                    ],
                )?;
            }
            for (rank, evidence) in output.raw_similarities.iter().enumerate() {
                transaction.execute(
                    "INSERT INTO semantic_evidence(
                        asset_id, model_name, model_version, analysis_version, taxonomy_version,
                        source_fingerprint, rank, label, display_name, similarity, category_group,
                        generated_at
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        candidate.id,
                        &candidate.model_name,
                        &candidate.model_version,
                        &candidate.analysis_version,
                        &candidate.taxonomy_version,
                        candidate.fingerprint,
                        rank as i64,
                        evidence.label_id,
                        evidence.display_name,
                        evidence.similarity,
                        evidence.category_group,
                        timestamp,
                    ],
                )?;
            }
            let mut embedding_bytes = Vec::with_capacity(output.embedding.len() * 4);
            for value in &output.embedding {
                embedding_bytes.extend_from_slice(&value.to_le_bytes());
            }
            transaction.execute(
                "INSERT INTO semantic_embeddings(
                    asset_id, model_name, model_version, analysis_version, source_fingerprint,
                    taxonomy_version, dimensions, vector_blob, generated_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(asset_id, model_name, model_version, analysis_version, source_fingerprint)
                 DO UPDATE SET taxonomy_version=excluded.taxonomy_version,
                               dimensions=excluded.dimensions, vector_blob=excluded.vector_blob,
                               generated_at=excluded.generated_at",
                params![
                    candidate.id,
                    &candidate.model_name,
                    &candidate.model_version,
                    &candidate.analysis_version,
                    candidate.fingerprint,
                    &candidate.taxonomy_version,
                    output.embedding.len() as i64,
                    embedding_bytes,
                    timestamp,
                ],
            )?;
            transaction.execute(
                "UPDATE assets SET semantic_status='completed', semantic_error=NULL,
                                   semantic_analyzed_at=?2,
                                   classification_revision=classification_revision+1
                 WHERE id=?1",
                params![candidate.id, timestamp],
            )?;
            transaction.execute(
                "UPDATE analysis_job_items SET status='completed', error_message=NULL, updated_at=?3
                 WHERE job_id=?1 AND asset_id=?2",
                params![job_id, candidate.id, timestamp],
            )?;
            completed += 1;
        }
        transaction.commit()?;
        Ok((completed, skipped))
    }

    pub fn save_subject_result(
        &self,
        candidate: &SemanticAssetCandidate,
        output: &SubjectAnalysisOutput,
    ) -> AppResult<bool> {
        let entries = [(candidate, output)];
        let (completed, _) = self.save_subject_results(&entries)?;
        Ok(completed == 1)
    }

    pub fn save_subject_results(
        &self,
        entries: &[(&SemanticAssetCandidate, &SubjectAnalysisOutput)],
    ) -> AppResult<(usize, usize)> {
        if entries.is_empty() {
            return Ok((0, 0));
        }
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let mut completed = 0;
        let mut skipped = 0;
        for (candidate, output) in entries {
            let current_fingerprint: Option<String> = transaction
                .query_row(
                    "SELECT fingerprint FROM assets WHERE id=?1",
                    [candidate.id],
                    |row| row.get(0),
                )
                .optional()?;
            if current_fingerprint.as_deref() != Some(candidate.fingerprint.as_str()) {
                skipped += 1;
                continue;
            }
            delete_subject_identity(&transaction, candidate.id)?;
            delete_legacy_subject_identity(&transaction, candidate.id)?;
            delete_superseded_subject_identity(&transaction, candidate.id)?;
            let timestamp = now();
            transaction.execute(
                "INSERT INTO subject_analysis_runs(
                    asset_id, source_fingerprint, model_name, model_version,
                    analysis_version, taxonomy_version, status, error_message, analyzed_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, 'completed', NULL, ?7)",
                params![
                    candidate.id,
                    candidate.fingerprint,
                    SUBJECT_MODEL_NAME,
                    SUBJECT_MODEL_VERSION,
                    SUBJECT_ANALYSIS_VERSION,
                    SUBJECT_TAXONOMY_VERSION,
                    timestamp,
                ],
            )?;
            for prediction in &output.predictions {
                transaction.execute(
                    "INSERT INTO subject_labels(
                        asset_id, label, display_name, similarity, threshold, model_name,
                        model_version, analysis_version, taxonomy_version, source_fingerprint,
                        generated_at
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        candidate.id,
                        prediction.label_id,
                        prediction.display_name,
                        prediction.similarity,
                        prediction.threshold,
                        SUBJECT_MODEL_NAME,
                        SUBJECT_MODEL_VERSION,
                        SUBJECT_ANALYSIS_VERSION,
                        SUBJECT_TAXONOMY_VERSION,
                        candidate.fingerprint,
                        timestamp,
                    ],
                )?;
            }
            transaction.execute(
                "UPDATE assets SET classification_revision=classification_revision+1 WHERE id=?1",
                [candidate.id],
            )?;
            completed += 1;
        }
        transaction.commit()?;
        Ok((completed, skipped))
    }

    pub fn save_subject_failure(
        &self,
        candidate: &SemanticAssetCandidate,
        error: &str,
    ) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let current_fingerprint: Option<String> = transaction
            .query_row(
                "SELECT fingerprint FROM assets WHERE id=?1",
                [candidate.id],
                |row| row.get(0),
            )
            .optional()?;
        if current_fingerprint.as_deref() == Some(candidate.fingerprint.as_str()) {
            let has_completed_result: bool = transaction.query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM subject_analysis_runs
                    WHERE asset_id=?1 AND source_fingerprint=?2
                      AND model_name=?3 AND model_version=?4
                      AND analysis_version=?5 AND taxonomy_version=?6
                      AND status='completed'
                 )",
                params![
                    candidate.id,
                    candidate.fingerprint,
                    SUBJECT_MODEL_NAME,
                    SUBJECT_MODEL_VERSION,
                    SUBJECT_ANALYSIS_VERSION,
                    SUBJECT_TAXONOMY_VERSION,
                ],
                |row| row.get(0),
            )?;
            if has_completed_result {
                transaction.commit()?;
                return Ok(());
            }
            delete_subject_identity(&transaction, candidate.id)?;
            transaction.execute(
                "INSERT INTO subject_analysis_runs(
                    asset_id, source_fingerprint, model_name, model_version,
                    analysis_version, taxonomy_version, status, error_message, analyzed_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, 'failed', ?7, ?8)",
                params![
                    candidate.id,
                    candidate.fingerprint,
                    SUBJECT_MODEL_NAME,
                    SUBJECT_MODEL_VERSION,
                    SUBJECT_ANALYSIS_VERSION,
                    SUBJECT_TAXONOMY_VERSION,
                    error,
                    now(),
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn clear_subject_data(&self) -> AppResult<u64> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let count = transaction.query_row(
            "SELECT COUNT(DISTINCT asset_id) FROM subject_analysis_runs",
            [],
            |row| row.get::<_, i64>(0),
        )?;
        transaction.execute(
            "UPDATE assets SET classification_revision=classification_revision+1
             WHERE id IN (SELECT DISTINCT asset_id FROM subject_analysis_runs)",
            [],
        )?;
        transaction.execute("DELETE FROM subject_labels", [])?;
        transaction.execute("DELETE FROM subject_analysis_runs", [])?;
        transaction.commit()?;
        Ok(count as u64)
    }

    pub fn fail_semantic_item(&self, job_id: &str, asset_id: i64, error: &str) -> AppResult<()> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let timestamp = now();
        let has_cached_result = has_semantic_result_for_current_source("assets");
        transaction.execute(
            "UPDATE analysis_job_items SET status='failed', error_message=?3, updated_at=?4
             WHERE job_id=?1 AND asset_id=?2",
            params![job_id, asset_id, error, timestamp],
        )?;
        transaction.execute(
            &format!(
                "UPDATE assets SET
                    semantic_status=CASE
                        WHEN semantic_status='completed' AND {has_cached_result}
                        THEN 'completed' ELSE 'failed' END,
                    semantic_error=CASE
                        WHEN semantic_status='completed' AND {has_cached_result}
                        THEN semantic_error ELSE ?2 END,
                    classification_revision=classification_revision+
                        CASE WHEN semantic_status='completed' AND {has_cached_result}
                             THEN 0 ELSE 1 END
                 WHERE id=?1"
            ),
            params![asset_id, error],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn update_semantic_job_progress(&self, progress: &SemanticProgress) -> AppResult<()> {
        let _ = self.update_semantic_job_progress_if_active(progress)?;
        Ok(())
    }

    pub fn update_semantic_job_progress_if_active(
        &self,
        progress: &SemanticProgress,
    ) -> AppResult<bool> {
        let connection = self.open()?;
        let changed = connection.execute(
            "UPDATE analysis_jobs SET status=?2, progress_current=?3, progress_total=?4,
                completed_count=?5, failed_count=?6, skipped_count=?7,
                execution_backend=?8, error_message=?9, updated_at=?10
             WHERE id=?1 AND job_type='semantic_classification'
               AND (status NOT IN ('completed', 'cancelled', 'failed') OR status=?2)",
            params![
                &progress.job_id,
                &progress.status,
                as_i64(progress.processed),
                as_i64(progress.total),
                as_i64(progress.completed),
                as_i64(progress.failed),
                as_i64(progress.skipped),
                &progress.execution_backend,
                &progress.error,
                now(),
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn latest_semantic_progress(&self, library_id: i64) -> AppResult<Option<SemanticProgress>> {
        let connection = self.open()?;
        connection
            .query_row(
                "SELECT id, library_id, status, progress_total, progress_current,
                        completed_count, failed_count, skipped_count, execution_backend,
                        model_name, model_version, error_message
                 FROM analysis_jobs
                 WHERE library_id=?1 AND job_type='semantic_classification'
                 ORDER BY created_at DESC LIMIT 1",
                [library_id],
                |row| {
                    Ok(SemanticProgress {
                        job_id: row.get(0)?,
                        library_id: row.get(1)?,
                        status: row.get(2)?,
                        total: row.get::<_, i64>(3)?.max(0) as u64,
                        processed: row.get::<_, i64>(4)?.max(0) as u64,
                        completed: row.get::<_, i64>(5)?.max(0) as u64,
                        failed: row.get::<_, i64>(6)?.max(0) as u64,
                        skipped: row.get::<_, i64>(7)?.max(0) as u64,
                        current_asset_id: None,
                        current_path: None,
                        execution_backend: row.get(8)?,
                        model_name: row.get(9)?,
                        model_version: row.get(10)?,
                        error: row.get(11)?,
                        ..SemanticProgress::default()
                    })
                },
            )
            .optional()
            .map_err(AppError::from)
    }

    pub fn semantic_progress_by_job(&self, job_id: &str) -> AppResult<Option<SemanticProgress>> {
        let connection = self.open()?;
        connection
            .query_row(
                "SELECT id, library_id, status, progress_total, progress_current,
                        completed_count, failed_count, skipped_count, execution_backend,
                        model_name, model_version, error_message
                 FROM analysis_jobs
                 WHERE id=?1 AND job_type='semantic_classification'",
                [job_id],
                semantic_progress_from_row,
            )
            .optional()
            .map_err(AppError::from)
    }

    pub fn recoverable_semantic_jobs(&self) -> AppResult<Vec<(String, i64)>> {
        let connection = self.open()?;
        let mut statement = connection.prepare(
            "SELECT id, library_id FROM analysis_jobs
             WHERE job_type='semantic_classification' AND status='queued'
             ORDER BY created_at ASC",
        )?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    pub fn pending_semantic_candidates(
        &self,
        job_id: &str,
    ) -> AppResult<Vec<SemanticAssetCandidate>> {
        let connection = self.open()?;
        let thumbnail_spec = sql_literal(crate::imaging::THUMBNAIL_SPEC);
        let mut statement = connection.prepare(&format!(
            "SELECT a.id, a.absolute_path, ji.source_fingerprint, t.cache_path,
                    aj.model_name, aj.model_version, aj.analysis_version
             FROM analysis_job_items ji
             JOIN analysis_jobs aj ON aj.id=ji.job_id
             JOIN assets a ON a.id=ji.asset_id
             LEFT JOIN thumbnails t
               ON t.asset_id=a.id AND t.spec={thumbnail_spec} AND t.status='ready'
              AND t.source_modified_at=a.modified_at AND t.source_size=a.file_size
             WHERE ji.job_id=?1 AND ji.status IN('queued', 'running')
             ORDER BY ji.id ASC"
        ))?;
        let rows = statement.query_map([job_id], |row| {
            let absolute_path = PathBuf::from(row.get::<_, String>(1)?);
            Ok(SemanticAssetCandidate {
                id: row.get(0)?,
                absolute_path: absolute_path.clone(),
                // A queued item can outlive its cache after a source change.
                // Keep it in the job so the worker records a visible failure,
                // but never substitute the full-resolution source path.
                analysis_path: row
                    .get::<_, Option<String>>(3)?
                    .map(PathBuf::from)
                    .unwrap_or_default(),
                fingerprint: row.get(2)?,
                model_name: row.get(4)?,
                model_version: row.get(5)?,
                analysis_version: row.get(6)?,
                taxonomy_version: TAXONOMY_VERSION.into(),
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    pub fn cancel_semantic_job(&self, job_id: &str) -> AppResult<()> {
        let _ = self.cancel_semantic_job_if_active(job_id)?;
        Ok(())
    }

    pub fn cancel_semantic_job_if_active(&self, job_id: &str) -> AppResult<bool> {
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        let status: Option<String> = transaction
            .query_row(
                "SELECT status FROM analysis_jobs
                 WHERE id=?1 AND job_type='semantic_classification'",
                [job_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(status) = status else {
            transaction.commit()?;
            return Ok(false);
        };
        if is_terminal_semantic_job_status(&status) {
            transaction.commit()?;
            return Ok(false);
        }
        let timestamp = now();
        let has_cached_result = has_semantic_result_for_current_source("assets");
        transaction.execute(
            &format!(
                "UPDATE assets SET
                    semantic_status=CASE
                        WHEN semantic_status='completed' AND {has_cached_result}
                        THEN 'completed' ELSE 'not_analyzed' END,
                    semantic_error=CASE
                        WHEN semantic_status='completed' AND {has_cached_result}
                        THEN semantic_error ELSE NULL END
                 WHERE id IN(
                SELECT asset_id FROM analysis_job_items
                WHERE job_id=?1 AND status IN('queued', 'running')
             )"
            ),
            [job_id],
        )?;
        transaction.execute(
            "UPDATE analysis_job_items
             SET status='cancelled', error_message=NULL, updated_at=?2
             WHERE job_id=?1 AND status IN('queued', 'running')",
            params![job_id, timestamp],
        )?;
        let changed = transaction.execute(
            "UPDATE analysis_jobs SET status='cancelled', updated_at=?2 WHERE id=?1
             AND job_type='semantic_classification'
             AND status NOT IN ('completed', 'cancelled', 'failed')",
            params![job_id, timestamp],
        )?;
        transaction.commit()?;
        Ok(changed > 0)
    }

    pub fn get_asset_detail(&self, asset_id: i64) -> AppResult<AssetDetail> {
        let connection = self.open()?;
        let mut asset = load_asset_by_id(&connection, asset_id)?;
        asset.semantic_labels = semantic_labels_for_asset(&connection, asset.id)?;
        asset.classification = effective_classification_for_asset(&connection, &asset)?;
        apply_effective_fields(&mut asset);
        Ok(AssetDetail { asset })
    }

    pub fn update_classification_override(
        &self,
        asset_id: i64,
        field: &str,
        value: Option<serde_json::Value>,
    ) -> AppResult<AssetDetail> {
        if field == FIELD_AUXILIARY_TAGS || !crate::classification::is_registry_field(field) {
            return Err(AppError::InvalidArgument(format!(
                "field {field} is not a scalar classification override"
            )));
        }
        let normalized = value
            .map(|value| normalize_override_value(field, value))
            .transpose()?;
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        ensure_asset_exists(&transaction, asset_id)?;
        match normalized {
            Some(value) => {
                transaction.execute(
                    "INSERT OR REPLACE INTO manual_classification_overrides(
                        asset_id, field, value_json, updated_at
                     ) VALUES(?1, ?2, ?3, ?4)",
                    params![asset_id, field, serde_json::to_string(&value)?, now()],
                )?;
            }
            None => {
                transaction.execute(
                    "DELETE FROM manual_classification_overrides
                     WHERE asset_id=?1 AND field=?2",
                    params![asset_id, field],
                )?;
            }
        }
        bump_classification_revision(&transaction, asset_id)?;
        transaction.commit()?;
        self.get_asset_detail(asset_id)
    }

    pub fn update_asset_rating(&self, asset_id: i64, rating: i64) -> AppResult<AssetDetail> {
        if !(0..=5).contains(&rating) {
            return Err(AppError::InvalidArgument(
                "asset rating must be between 0 and 5".to_owned(),
            ));
        }
        let connection = self.open()?;
        ensure_asset_exists(&connection, asset_id)?;
        connection.execute(
            "UPDATE assets SET rating=?1 WHERE id=?2",
            params![rating, asset_id],
        )?;
        self.get_asset_detail(asset_id)
    }

    pub fn apply_batch_rating(
        &self,
        asset_ids: &[i64],
        change: BatchRatingChange,
    ) -> AppResult<()> {
        let (sql, value) = match (change.rating, change.delta) {
            (Some(rating), None) if (0..=5).contains(&rating) => {
                ("UPDATE assets SET rating=?1 WHERE id=?2", rating)
            }
            (None, Some(delta)) if (-5..=5).contains(&delta) && delta != 0 => (
                "UPDATE assets SET rating=MIN(5, MAX(0, rating+?1)) WHERE id=?2",
                delta,
            ),
            _ => {
                return Err(AppError::InvalidArgument(
                    "provide one rating (0–5) or a nonzero delta (-5–5)".into(),
                ));
            }
        };
        if asset_ids.iter().any(|id| *id <= 0) {
            return Err(AppError::InvalidArgument(
                "asset IDs must be positive".into(),
            ));
        }
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        {
            let mut update = transaction.prepare_cached(sql)?;
            let mut seen = HashSet::new();
            for &id in asset_ids {
                if seen.insert(id) && update.execute(params![value, id])? != 1 {
                    return Err(AppError::NotFound(format!("asset {id}")));
                }
            }
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn update_asset_color_label(
        &self,
        asset_id: i64,
        color_label: Option<&str>,
    ) -> AppResult<AssetDetail> {
        if let Some(color_label) = color_label
            && !matches!(color_label, "red" | "yellow" | "green" | "blue" | "purple")
        {
            return Err(AppError::InvalidArgument(
                "asset color label is not supported".to_owned(),
            ));
        }
        let connection = self.open()?;
        ensure_asset_exists(&connection, asset_id)?;
        connection.execute(
            "UPDATE assets SET color_label=?1 WHERE id=?2",
            params![color_label, asset_id],
        )?;
        self.get_asset_detail(asset_id)
    }

    pub fn update_tag_override(
        &self,
        asset_id: i64,
        tag_id: &str,
        state: Option<&str>,
    ) -> AppResult<AssetDetail> {
        let tag_id = normalize_tag_id(tag_id)?;
        if let Some(state) = state
            && !matches!(state, "add" | "remove")
        {
            return Err(AppError::InvalidArgument(
                "tag override state must be add or remove".to_owned(),
            ));
        }
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        ensure_asset_exists(&transaction, asset_id)?;
        match state {
            Some(state) => {
                transaction.execute(
                    "INSERT OR REPLACE INTO manual_tag_overrides(
                        asset_id, tag_id, state, updated_at
                     ) VALUES(?1, ?2, ?3, ?4)",
                    params![asset_id, tag_id, state, now()],
                )?;
            }
            None => {
                transaction.execute(
                    "DELETE FROM manual_tag_overrides
                     WHERE asset_id=?1 AND tag_id=?2",
                    params![asset_id, tag_id],
                )?;
            }
        }
        bump_classification_revision(&transaction, asset_id)?;
        transaction.commit()?;
        self.get_asset_detail(asset_id)
    }

    pub fn restore_auto_classification(
        &self,
        asset_id: i64,
        field: Option<&str>,
    ) -> AppResult<AssetDetail> {
        if let Some(field) = field
            && !crate::classification::is_registry_field(field)
        {
            return Err(AppError::InvalidArgument(format!(
                "unknown classification field {field}"
            )));
        }
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        ensure_asset_exists(&transaction, asset_id)?;
        let changed = if field == Some(FIELD_AUXILIARY_TAGS) {
            transaction.execute(
                "DELETE FROM manual_tag_overrides WHERE asset_id=?1",
                [asset_id],
            )?
        } else if let Some(field) = field {
            transaction.execute(
                "DELETE FROM manual_classification_overrides
                 WHERE asset_id=?1 AND field=?2",
                params![asset_id, field],
            )?
        } else {
            let mut changed = transaction.execute(
                "DELETE FROM manual_classification_overrides WHERE asset_id=?1",
                [asset_id],
            )?;
            changed += transaction.execute(
                "DELETE FROM manual_tag_overrides WHERE asset_id=?1",
                [asset_id],
            )?;
            changed
        };
        if changed > 0 {
            bump_classification_revision(&transaction, asset_id)?;
        }
        transaction.commit()?;
        self.get_asset_detail(asset_id)
    }

    pub fn batch_update_classification(
        &self,
        asset_ids: &[i64],
        field: &str,
        value: serde_json::Value,
    ) -> AppResult<u64> {
        if asset_ids.is_empty() {
            return Ok(0);
        }
        if field == FIELD_AUXILIARY_TAGS || !crate::classification::is_registry_field(field) {
            return Err(AppError::InvalidArgument(format!(
                "field {field} is not supported by batch classification update"
            )));
        }
        let value = normalize_override_value(field, value)?;
        let value_json = serde_json::to_string(&value)?;
        let mut connection = self.open()?;
        let transaction = connection.transaction()?;
        for asset_id in asset_ids {
            ensure_asset_exists(&transaction, *asset_id)?;
            transaction.execute(
                "INSERT OR REPLACE INTO manual_classification_overrides(
                    asset_id, field, value_json, updated_at
                 ) VALUES(?1, ?2, ?3, ?4)",
                params![asset_id, field, value_json, now()],
            )?;
            bump_classification_revision(&transaction, *asset_id)?;
        }
        transaction.commit()?;
        Ok(asset_ids.len() as u64)
    }

    pub fn thumbnail_path(&self, asset_id: i64) -> AppResult<PathBuf> {
        let connection = self.open()?;
        let path: Option<String> = connection
            .query_row(
                "SELECT cache_path FROM thumbnails
                 WHERE asset_id = ?1 AND spec = ?2 AND status = 'ready'",
                params![asset_id, crate::imaging::THUMBNAIL_SPEC],
                |row| row.get(0),
            )
            .optional()?;
        path.map(PathBuf::from)
            .ok_or_else(|| AppError::NotFound(format!("thumbnail for asset {asset_id}")))
    }

    #[cfg(test)]
    fn migration_version(&self) -> AppResult<i64> {
        let connection = self.open()?;
        connection
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .map_err(AppError::from)
    }
}

fn ensure_asset_exists(connection: &Connection, asset_id: i64) -> AppResult<()> {
    let exists: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM assets WHERE id=?1)",
        [asset_id],
        |row| row.get(0),
    )?;
    if exists {
        Ok(())
    } else {
        Err(AppError::NotFound(format!("asset {asset_id}")))
    }
}

fn create_verified_catalog_backup(
    connection: &Connection,
    database_path: &Path,
    schema_version: i64,
    purpose: &str,
) -> AppResult<CatalogBackupSnapshot> {
    let database_parent = database_path.parent().unwrap_or_else(|| Path::new("."));
    let backup_directory = database_parent.join("catalog-backups");
    std::fs::create_dir_all(&backup_directory)?;
    let id = uuid::Uuid::new_v4().to_string();
    let backup_path = backup_directory.join(format!("catalog-{id}.sqlite3"));
    let backup_path_string = backup_path.to_string_lossy().into_owned();
    let created_at = now();

    // VACUUM INTO asks SQLite for a consistent snapshot, including committed
    // WAL content. Copying the live database file would not provide that.
    connection.execute("VACUUM INTO ?1", [&backup_path_string])?;
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&backup_path)?
        .sync_all()?;

    let (integrity_check, foreign_key_check_count, restored_version) =
        verify_catalog_snapshot(&backup_path, schema_version)?;
    if restored_version != schema_version {
        return Err(AppError::InvalidArgument(format!(
            "catalog backup schema mismatch: expected {schema_version}, found {restored_version}"
        )));
    }

    // Verify an independently materialized copy of the snapshot, without
    // invoking file-operation recovery or replaying any file job. The unique
    // CREATE_NEW drill file is retained and its path/hash are written to the
    // manifest; deleting it by path would weaken ownership guarantees.
    let restore_check_path = backup_directory.join(format!("restore-check-{id}.sqlite3"));
    let mut restore_check_file = create_restore_check_file(&restore_check_path)?;
    let mut backup_reader = File::open(&backup_path)?;
    std::io::copy(&mut backup_reader, &mut restore_check_file)?;
    restore_check_file.sync_all()?;
    drop(restore_check_file);
    let (_, restore_foreign_key_count, restore_schema_version) =
        verify_catalog_snapshot(&restore_check_path, schema_version)?;
    if restore_foreign_key_count != 0 || restore_schema_version != schema_version {
        return Err(AppError::InvalidArgument(
            "catalog backup restore drill did not match the source schema".into(),
        ));
    }

    let backup_blake3 = blake3_file(&backup_path)?;
    let restore_check_blake3 = blake3_file(&restore_check_path)?;
    if restore_check_blake3 != backup_blake3 {
        return Err(AppError::InvalidArgument(
            "catalog backup restore drill did not preserve the snapshot bytes".into(),
        ));
    }
    let database_identity = serde_json::to_string(&serde_json::json!({
        "canonicalPathKey": identity_key(database_path),
    }))?;
    let verified_at = now();
    let restore_check = "restored_and_verified".to_string();
    let manifest = serde_json::to_vec_pretty(&serde_json::json!({
        "version": 1,
        "id": id,
        "purpose": purpose,
        "backupPath": backup_path_string,
        "schemaVersion": schema_version,
        "databaseIdentity": database_identity,
        "backupBlake3": backup_blake3,
        "integrityCheck": integrity_check,
        "foreignKeyCheckCount": foreign_key_check_count,
        "restoreCheck": restore_check,
        "restoreCheckPath": restore_check_path.to_string_lossy(),
        "restoreCheckBlake3": restore_check_blake3,
        "createdAt": created_at,
        "verifiedAt": verified_at,
    }))?;
    let manifest_path = backup_directory.join(format!("catalog-{id}.manifest.json"));
    let mut manifest_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&manifest_path)?;
    std::io::Write::write_all(&mut manifest_file, &manifest)?;
    manifest_file.sync_all()?;
    Ok(CatalogBackupSnapshot {
        id,
        backup_path: backup_path_string,
        schema_version,
        purpose: purpose.to_string(),
        database_identity,
        backup_blake3,
        integrity_check,
        foreign_key_check_count,
        restore_check,
        created_at,
        verified_at,
    })
}

fn create_restore_check_file(path: &Path) -> AppResult<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 0x0000_0001;
        const FILE_SHARE_WRITE: u32 = 0x0000_0002;
        const FILE_SHARE_DELETE: u32 = 0x0000_0004;
        options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE);
    }
    Ok(options.open(path)?)
}

pub(crate) fn blake3_file(path: &Path) -> AppResult<String> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let bytes_read = file.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

pub(crate) fn verify_catalog_snapshot(
    path: &Path,
    expected_schema_version: i64,
) -> AppResult<(String, i64, i64)> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let integrity_check: String =
        connection.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    if integrity_check != "ok" {
        return Err(AppError::InvalidArgument(format!(
            "catalog snapshot integrity check failed: {integrity_check}"
        )));
    }
    let foreign_key_check_count: i64 =
        connection.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })?;
    if foreign_key_check_count != 0 {
        return Err(AppError::InvalidArgument(format!(
            "catalog snapshot contains {foreign_key_check_count} foreign-key violations"
        )));
    }
    let schema_version: i64 = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    if schema_version != expected_schema_version {
        return Err(AppError::InvalidArgument(format!(
            "catalog snapshot schema mismatch: expected {expected_schema_version}, found {schema_version}"
        )));
    }
    Ok((integrity_check, foreign_key_check_count, schema_version))
}

fn bump_classification_revision(connection: &Connection, asset_id: i64) -> AppResult<()> {
    connection.execute(
        "UPDATE assets SET classification_revision=classification_revision+1 WHERE id=?1",
        [asset_id],
    )?;
    Ok(())
}

fn load_asset_by_id(connection: &Connection, asset_id: i64) -> AppResult<AssetListItem> {
    connection
        .query_row(
            "SELECT a.id, a.library_id, a.absolute_path, a.relative_path, a.file_name,
                    a.extension, a.file_size, a.modified_at, a.width, a.height,
                    a.orientation, a.capture_time, a.camera_make, a.camera_model,
                    a.lens_model, a.exposure_time, a.aperture, a.iso, a.focal_length,
                    a.file_status, a.scan_status, a.analysis_status, a.error_message, t.status,
                    tf.brightness_mean, tf.contrast, tf.tone_label,
                    cf.saturation_mean, cf.chroma_mean, cf.saturation_label, cf.dominant_color_rgb,
                    cf.dominant_color_category, cf.neutral_ratio, cf.dominant_color_coverage,
                    a.semantic_status, a.semantic_error,
                    a.semantic_analyzed_at, a.rating, a.color_label, cf.dominant_colors_json,
                    a.is_favorite
             FROM assets a
             LEFT JOIN thumbnails t ON t.asset_id=a.id AND t.spec=?1
             LEFT JOIN tone_features tf ON tf.asset_id=a.id
             LEFT JOIN color_features cf ON cf.asset_id=a.id
             WHERE a.id=?2",
            params![crate::imaging::THUMBNAIL_SPEC, asset_id],
            |row| {
                let width: Option<i64> = row.get(8)?;
                let height: Option<i64> = row.get(9)?;
                let orientation: Option<i64> = row.get(10)?;
                let thumbnail_status: Option<String> = row.get(23)?;
                Ok(AssetListItem {
                    id: row.get(0)?,
                    library_id: row.get(1)?,
                    absolute_path: row.get(2)?,
                    relative_path: row.get(3)?,
                    file_name: row.get(4)?,
                    extension: row.get(5)?,
                    file_size: row.get(6)?,
                    modified_at: row.get(7)?,
                    width: width.map(|value| value as u32),
                    height: height.map(|value| value as u32),
                    orientation: orientation.map(|value| value as u32),
                    capture_time: row.get(11)?,
                    camera_make: row.get(12)?,
                    camera_model: row.get(13)?,
                    lens_model: row.get(14)?,
                    exposure_time: row.get(15)?,
                    aperture: row.get(16)?,
                    iso: row.get(17)?,
                    focal_length: row.get(18)?,
                    file_status: row.get(19)?,
                    scan_status: row.get(20)?,
                    analysis_status: row.get(21)?,
                    error_message: row.get(22)?,
                    thumbnail_available: thumbnail_status.as_deref() == Some("ready"),
                    brightness: row.get(24)?,
                    contrast: row.get(25)?,
                    tone_label: row.get(26)?,
                    saturation: row.get(27)?,
                    chroma: row.get(28)?,
                    saturation_label: row.get(29)?,
                    dominant_color: row.get(30)?,
                    dominant_color_category: row.get(31)?,
                    color_palette: parse_color_palette(row.get(39)?),
                    neutral_ratio: row.get(32)?,
                    dominant_color_coverage: row.get(33)?,
                    semantic_status: row.get(34)?,
                    semantic_error: row.get(35)?,
                    semantic_analyzed_at: row.get(36)?,
                    rating: row.get(37)?,
                    color_label: row.get(38)?,
                    is_favorite: row.get(40)?,
                    semantic_labels: Vec::new(),
                    classification: EffectiveClassification::default(),
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound(format!("asset {asset_id}")))
}

fn legacy_asset_query(
    library_id: i64,
    sort: AssetSortField,
    direction: SortDirection,
    page: u32,
    page_size: u32,
    filter: &AssetFilter,
) -> AssetQuery {
    let root = AssetQueryRoot::Source { library_id };
    AssetQuery {
        version: ASSET_QUERY_VERSION,
        root,
        include_descendants: true,
        filter: filter.clone(),
        sort,
        sort_color: None,
        direction,
        page,
        page_size,
    }
}

fn validate_asset_query(query: &AssetQuery) -> AppResult<()> {
    if query.version != ASSET_QUERY_VERSION {
        return Err(AppError::InvalidArgument(format!(
            "unsupported asset query version: {}",
            query.version
        )));
    }
    let filter = &query.filter;
    let valid_time = |value: &str| {
        let bytes = value.as_bytes();
        bytes.len() == 5
            && bytes[2] == b':'
            && bytes[0..2].iter().all(u8::is_ascii_digit)
            && bytes[3..5].iter().all(u8::is_ascii_digit)
            && &value[0..2] < "24"
            && &value[3..5] < "60"
    };
    if filter.unlabeled_only && !filter.color_labels.is_empty()
        || filter.excluded_collection_id.is_some_and(|id| id <= 0)
        || filter
            .orientations
            .iter()
            .any(|v| !matches!(v.as_str(), "landscape" | "portrait" | "square"))
        || filter
            .aspect_ratios
            .iter()
            .any(|v| !matches!(v.as_str(), "1:1" | "3:2" | "4:3" | "16:9"))
        || filter
            .formats
            .iter()
            .any(|v| !matches!(v.as_str(), "jpg" | "png" | "webp"))
        || filter.min_long_edge.is_some_and(|v| v <= 0)
        || filter.max_long_edge.is_some_and(|v| v <= 0)
        || matches!((filter.min_long_edge, filter.max_long_edge), (Some(min), Some(max)) if min > max)
        || filter
            .captured_time_from
            .as_deref()
            .is_some_and(|v| !valid_time(v))
        || filter
            .captured_time_to
            .as_deref()
            .is_some_and(|v| !valid_time(v))
    {
        return Err(AppError::InvalidArgument(
            "invalid extended asset filter".into(),
        ));
    }
    let capture_filter_value_count = [
        query.filter.capture_metadata.camera.len(),
        query.filter.capture_metadata.lens.len(),
        query.filter.capture_metadata.focal_length.len(),
        query.filter.capture_metadata.shutter.len(),
        query.filter.capture_metadata.aperture.len(),
        query.filter.capture_metadata.iso.len(),
    ]
    .into_iter()
    .sum::<usize>();
    if capture_filter_value_count > MAX_CAPTURE_METADATA_FILTER_VALUES {
        return Err(AppError::InvalidArgument(format!(
            "too many capture metadata filter values (maximum {MAX_CAPTURE_METADATA_FILTER_VALUES})"
        )));
    }
    match query.root {
        AssetQueryRoot::All => {}
        AssetQueryRoot::Source { library_id }
        | AssetQueryRoot::Collection {
            collection_id: library_id,
        } if library_id <= 0 => {
            return Err(AppError::InvalidArgument(
                "asset query root id must be positive".into(),
            ));
        }
        AssetQueryRoot::Favorites => {}
        AssetQueryRoot::Source { .. } | AssetQueryRoot::Collection { .. } => {}
    }
    Ok(())
}

fn asset_query_scope_sql(query: &AssetQuery) -> (String, Vec<Value>) {
    match query.root {
        AssetQueryRoot::All => ("1=1".into(), Vec::new()),
        AssetQueryRoot::Source { library_id } => {
            if query.include_descendants {
                (
                    "a.library_id IN (
                        WITH RECURSIVE library_scope(library_id) AS (
                            SELECT id FROM libraries WHERE id=?
                            UNION
                            SELECT child.id
                            FROM libraries child
                            JOIN library_scope scope
                              ON child.parent_library_id=scope.library_id
                             AND child.parent_relation='source'
                        )
                        SELECT library_id FROM library_scope
                    )"
                    .into(),
                    vec![Value::Integer(library_id)],
                )
            } else {
                ("a.library_id=?".into(), vec![Value::Integer(library_id)])
            }
        }
        AssetQueryRoot::Collection { collection_id } => {
            if query.include_descendants {
                (
                    "EXISTS(
                        WITH RECURSIVE collection_scope(collection_id) AS (
                            SELECT id FROM collections WHERE id=?
                            UNION
                            SELECT child.id
                            FROM collections child
                            JOIN collection_scope parent
                              ON child.parent_collection_id=parent.collection_id
                        )
                        SELECT 1
                        FROM collection_assets membership
                        JOIN collection_scope scope
                          ON scope.collection_id=membership.collection_id
                        WHERE membership.asset_id=a.id
                    )"
                    .into(),
                    vec![Value::Integer(collection_id)],
                )
            } else {
                (
                    "EXISTS(
                        SELECT 1 FROM collection_assets membership
                        WHERE membership.collection_id=?
                          AND membership.asset_id=a.id
                    )"
                    .into(),
                    vec![Value::Integer(collection_id)],
                )
            }
        }
        AssetQueryRoot::Favorites => (
            "EXISTS(
                SELECT 1
                FROM collection_assets favorite_membership
                JOIN collections favorite_collection
                  ON favorite_collection.id=favorite_membership.collection_id
                WHERE favorite_collection.system_key='default_favorites'
                  AND favorite_membership.asset_id=a.id
            )"
            .into(),
            Vec::new(),
        ),
    }
}

fn asset_count_sql(where_sql: &str, filter: &AssetFilter) -> String {
    format!(
        "SELECT COUNT(*) FROM assets a{} WHERE {where_sql}",
        asset_filter_joins(filter)
    )
}

fn asset_filter_joins(filter: &AssetFilter) -> String {
    let needs_tone_features = !filter.tone_labels.is_empty()
        || filter.brightness_min.is_some()
        || filter.brightness_max.is_some();
    let has_hue_range = matches!(
        (filter.color_hue_center, filter.color_hue_width),
        (Some(center), Some(width)) if center.is_finite() && width.is_finite()
    );
    let needs_color_features = !filter.color_categories.is_empty()
        || has_hue_range
        || !filter.saturation_levels.is_empty()
        || filter.saturation_min.is_some()
        || filter.saturation_max.is_some();

    let mut sql = String::new();
    if needs_tone_features {
        sql.push_str(" LEFT JOIN tone_features tf ON tf.asset_id=a.id");
    }
    if needs_color_features {
        sql.push_str(" LEFT JOIN color_features cf ON cf.asset_id=a.id");
    }
    sql
}

fn asset_filter_sql(query: &AssetQuery) -> (String, Vec<Value>) {
    let active_model_name = active_semantic_model_sql("name", SIGLIP2_MODEL_NAME);
    let active_model_version = active_semantic_model_sql("version", SIGLIP2_MODEL_VERSION);
    let active_analysis_version =
        active_semantic_model_sql("analysis_version", SIGLIP2_ANALYSIS_VERSION);
    let (scope_sql, mut values) = asset_query_scope_sql(query);
    let mut clauses = vec![scope_sql];
    let filter = &query.filter;
    if filter.favorite_only {
        clauses.push(
            "EXISTS(
                SELECT 1 FROM collection_assets favorite_membership
                JOIN collections favorite_collection
                  ON favorite_collection.id=favorite_membership.collection_id
                WHERE favorite_collection.system_key='default_favorites'
                  AND favorite_membership.asset_id=a.id
            )"
            .into(),
        );
    }
    if let Some(collection_id) = filter.collection_id {
        clauses.push(
            "EXISTS(SELECT 1 FROM collection_assets source_collection
                    WHERE source_collection.collection_id=? AND source_collection.asset_id=a.id)"
                .into(),
        );
        values.push(Value::Integer(collection_id));
    }
    let primary_filter_requested = !filter.primary_categories.is_empty();
    let primary_categories = filter
        .primary_categories
        .iter()
        .filter_map(|value| {
            canonical_topic_id(value).map(|canonical| {
                let mut ids = vec![canonical.to_owned()];
                ids.extend(
                    legacy_topic_filter_aliases(canonical)
                        .iter()
                        .map(|alias| (*alias).to_owned()),
                );
                ids
            })
        })
        .flatten()
        .collect::<Vec<_>>();
    let mut primary_categories = primary_categories;
    primary_categories.sort();
    primary_categories.dedup();
    let auxiliary_filter_requested = !filter.auxiliary_tags.is_empty();
    let mut auxiliary_tags = filter
        .auxiliary_tags
        .iter()
        .map(|value| {
            if value == SUBJECT_UNKNOWN_FILTER_ID {
                vec![SUBJECT_UNKNOWN_FILTER_ID.to_owned()]
            } else if value == "plant" || value == "potted_plant" {
                vec!["plant".to_owned(), "potted_plant".to_owned()]
            } else if let Some(canonical) = canonical_subject_id(value) {
                let mut ids = vec![canonical.to_owned()];
                ids.extend(
                    legacy_subject_filter_aliases(canonical)
                        .iter()
                        .map(|alias| (*alias).to_owned()),
                );
                ids
            } else {
                vec![value.clone()]
            }
        })
        .collect::<Vec<_>>();
    auxiliary_tags.sort();
    auxiliary_tags.dedup();
    if let Some(search) = filter
        .search
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        clauses
            .push("(a.file_name LIKE ? ESCAPE '\\' OR a.relative_path LIKE ? ESCAPE '\\')".into());
        let value = format!("%{}%", escape_like(search));
        values.push(Value::Text(value.clone()));
        values.push(Value::Text(value));
    }
    if primary_filter_requested && primary_categories.is_empty() {
        clauses.push("0=1".into());
    } else if !primary_categories.is_empty() {
        let expression = primary_category_expression();
        clauses.push(format!(
            "{expression} IN ({})",
            placeholders(primary_categories.len())
        ));
        values.extend(primary_categories.into_iter().map(Value::Text));
    }
    if auxiliary_filter_requested && auxiliary_tags.is_empty() {
        clauses.push("0=1".into());
    } else if !auxiliary_tags.is_empty() {
        let predicates = auxiliary_tags
            .iter()
            .map(|tag_ids| {
                if tag_ids.len() == 1 && tag_ids[0] == SUBJECT_UNKNOWN_FILTER_ID {
                    subject_unknown_filter_sql()
                } else if tag_ids.iter().any(|tag_id| tag_id == "plant")
                    && tag_ids.iter().any(|tag_id| tag_id == "potted_plant")
                {
                    format!(
                        "({} OR {})",
                        subject_tag_filter_sql("plant"),
                        subject_tag_filter_sql("potted_plant")
                    )
                } else {
                    let add_tag_ids = placeholders(tag_ids.len());
                    let semantic_tag_ids = placeholders(tag_ids.len());
                    let subject_tag_ids = placeholders(tag_ids.len());
                    let remove_tag_ids = placeholders(tag_ids.len());
                    format!(
                        "(EXISTS(SELECT 1 FROM manual_tag_overrides add_tag
                                WHERE add_tag.asset_id=a.id AND add_tag.tag_id IN ({add_tag_ids})
                                  AND add_tag.state='add')
                         OR ((EXISTS(SELECT 1 FROM semantic_labels sl
                                      WHERE sl.asset_id=a.id AND sl.source_fingerprint=a.fingerprint
                                      AND sl.is_manual=0 AND sl.is_primary=0
                                        AND sl.category_group='subject'
                                        AND sl.model_name={model_name} AND sl.model_version={model_version}
                                        AND sl.analysis_version={analysis_version}
                                        AND sl.taxonomy_version={taxonomy_version}
                                        AND sl.label IN ({semantic_tag_ids}))
                                OR EXISTS(SELECT 1 FROM subject_labels subject
                                          WHERE subject.asset_id=a.id
                                            AND subject.source_fingerprint=a.fingerprint
                                            AND subject.model_name={subject_model_name}
                                            AND subject.model_version={subject_model_version}
                                            AND {subject_version_compatibility}
                                            AND subject.label IN ({subject_tag_ids})))
                             AND NOT EXISTS(SELECT 1 FROM manual_tag_overrides remove_tag
                                            WHERE remove_tag.asset_id=a.id
                                               AND remove_tag.tag_id IN ({remove_tag_ids})
                                               AND remove_tag.state='remove')))" ,
                        model_name = active_model_name,
                        model_version = active_model_version,
                        analysis_version = active_analysis_version,
                        taxonomy_version = sql_literal(TAXONOMY_VERSION),
                        subject_model_name = sql_literal(SUBJECT_MODEL_NAME),
                        subject_model_version = sql_literal(SUBJECT_MODEL_VERSION),
                        subject_version_compatibility =
                            subject_version_compatibility_sql("subject"),
                    )
                }
            })
            .collect::<Vec<_>>();
        let joiner = match filter.semantic_match {
            SemanticMatchMode::Any => " OR ",
            SemanticMatchMode::All => " AND ",
        };
        clauses.push(format!("({})", predicates.join(joiner)));
        for tag_ids in &auxiliary_tags {
            let is_unknown = tag_ids.len() == 1 && tag_ids[0] == SUBJECT_UNKNOWN_FILTER_ID;
            let is_plant_union = tag_ids.iter().any(|tag_id| tag_id == "plant")
                && tag_ids.iter().any(|tag_id| tag_id == "potted_plant");
            if !is_unknown && !is_plant_union {
                for _ in 0..4 {
                    values.extend(tag_ids.iter().cloned().map(Value::Text));
                }
            }
        }
    }
    if !filter.excluded_auxiliary_tags.is_empty() {
        // Reuse the exact effective-label predicates used for positive subject filters.
        let excluded = AssetQuery {
            root: AssetQueryRoot::All,
            filter: AssetFilter {
                auxiliary_tags: filter.excluded_auxiliary_tags.clone(),
                semantic_match: SemanticMatchMode::Any,
                ..AssetFilter::default()
            },
            ..query.clone()
        };
        let (predicate, parameters) = asset_filter_sql(&excluded);
        clauses.push(format!("NOT ({predicate})"));
        values.extend(parameters);
    }
    if let Some(collection_id) = filter.excluded_collection_id {
        let excluded = AssetQuery {
            root: AssetQueryRoot::Collection { collection_id },
            include_descendants: true,
            ..query.clone()
        };
        let (predicate, parameters) = asset_query_scope_sql(&excluded);
        clauses.push(format!("NOT ({predicate})"));
        values.extend(parameters);
    }
    add_string_in_filter(
        &mut clauses,
        &mut values,
        &effective_scalar_expression(FIELD_TONE, "tf.tone_label"),
        &filter.tone_labels,
    );
    add_palette_filter(&mut clauses, &mut values, &filter.color_categories);
    add_hue_range_filter(
        &mut clauses,
        &mut values,
        filter.color_hue_center,
        filter.color_hue_width,
        filter.color_hue_strictness,
    );
    if let Some(rating) = filter.ratings.iter().copied().max() {
        let operator = match filter.rating_comparison {
            RatingComparison::Gte => ">=",
            RatingComparison::Eq => "=",
            RatingComparison::Lte => "<=",
        };
        clauses.push(format!("a.rating {operator} ?"));
        values.push(Value::Integer(rating));
    }
    if filter.unlabeled_only {
        clauses.push("(a.color_label IS NULL OR a.color_label='')".into());
    } else {
        add_string_in_filter(
            &mut clauses,
            &mut values,
            "a.color_label",
            &filter.color_labels,
        );
    }
    add_geometry_and_time_filters(filter, &mut clauses, &mut values);
    add_string_in_filter(
        &mut clauses,
        &mut values,
        &effective_scalar_expression(FIELD_SATURATION_LEVEL, "cf.saturation_label"),
        &filter.saturation_levels,
    );
    add_number_bound(
        &mut clauses,
        &mut values,
        "tf.brightness_mean",
        ">=",
        filter.brightness_min,
    );
    add_number_bound(
        &mut clauses,
        &mut values,
        "tf.brightness_mean",
        "<=",
        filter.brightness_max,
    );
    add_number_bound(
        &mut clauses,
        &mut values,
        "cf.saturation_mean",
        ">=",
        filter.saturation_min,
    );
    add_number_bound(
        &mut clauses,
        &mut values,
        "cf.saturation_mean",
        "<=",
        filter.saturation_max,
    );
    if let Some(value) = filter
        .captured_from
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        clauses.push("a.capture_time>=?".into());
        values.push(Value::Text(value.into()));
    }
    if let Some(value) = filter
        .captured_to
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        clauses.push("a.capture_time<=?".into());
        values.push(Value::Text(if value.len() == 10 {
            format!("{value}T23:59:59.999")
        } else {
            value.into()
        }));
    }
    add_capture_metadata_filters(&filter.capture_metadata, &mut clauses, &mut values);
    match filter.analysis_status.as_deref() {
        Some("not_analyzed") => {
            clauses.push("a.semantic_status IN ('not_analyzed', 'queued', 'running')".into())
        }
        Some("failed") => clauses.push("a.semantic_status='failed'".into()),
        Some("completed") => clauses.push("a.semantic_status='completed'".into()),
        _ => {}
    }
    (clauses.join(" AND "), values)
}

fn add_geometry_and_time_filters(
    filter: &AssetFilter,
    clauses: &mut Vec<String>,
    values: &mut Vec<Value>,
) {
    let valid_dimensions = "a.width>0 AND a.height>0";
    if !filter.orientations.is_empty() {
        let predicates = filter
            .orientations
            .iter()
            .filter_map(|value| match value.as_str() {
                "landscape" => Some("a.width>a.height"),
                "portrait" => Some("a.height>a.width"),
                "square" => Some("a.width=a.height"),
                _ => None,
            })
            .collect::<Vec<_>>();
        clauses.push(format!(
            "({valid_dimensions} AND ({}))",
            predicates.join(" OR ")
        ));
    }
    if !filter.aspect_ratios.is_empty() {
        let mut predicates = Vec::new();
        for ratio in &filter.aspect_ratios {
            let value = match ratio.as_str() {
                "1:1" => 1.0,
                "3:2" => 1.5,
                "4:3" => 4.0 / 3.0,
                "16:9" => 16.0 / 9.0,
                _ => continue,
            };
            predicates.push(
                "(MAX(a.width,a.height)*1.0/MIN(a.width,a.height) BETWEEN ? AND ?)".to_owned(),
            );
            values.push(Value::Real(value * 0.99));
            values.push(Value::Real(value * 1.01));
        }
        clauses.push(format!(
            "({valid_dimensions} AND ({}))",
            predicates.join(" OR ")
        ));
    }
    if !filter.formats.is_empty() {
        let mut formats = filter.formats.clone();
        if formats.iter().any(|format| format == "jpg") {
            formats.push("jpeg".into());
        }
        clauses.push(format!(
            "LOWER(a.extension) IN ({})",
            placeholders(formats.len())
        ));
        values.extend(formats.into_iter().map(Value::Text));
    }
    if filter.min_long_edge.is_some() || filter.max_long_edge.is_some() {
        clauses.push(valid_dimensions.into());
        for (bound, operator) in [(filter.min_long_edge, ">="), (filter.max_long_edge, "<=")] {
            if let Some(bound) = bound {
                clauses.push(format!("MAX(a.width,a.height) {operator} ?"));
                values.push(Value::Integer(bound));
            }
        }
    }
    let from = filter.captured_time_from.as_deref();
    let to = filter.captured_time_to.as_deref();
    if from.is_some() || to.is_some() {
        clauses.push("length(a.capture_time)>=16".into());
        let mut bounds = Vec::new();
        if let Some(from) = from {
            bounds.push("substr(a.capture_time,12,5)>=?".to_owned());
            values.push(Value::Text(from.into()));
        }
        if let Some(to) = to {
            bounds.push("substr(a.capture_time,12,5)<=?".to_owned());
            values.push(Value::Text(to.into()));
        }
        let joiner = if matches!((from, to), (Some(start), Some(end)) if start > end) {
            " OR "
        } else {
            " AND "
        };
        clauses.push(format!("({})", bounds.join(joiner)));
    }
}

fn capture_metadata_value_sql(field: CaptureMetadataField) -> &'static str {
    match field {
        CaptureMetadataField::Camera => "capture_camera_label(a.camera_make, a.camera_model)",
        CaptureMetadataField::Lens => "capture_lens_label(a.lens_model)",
        CaptureMetadataField::FocalLength => "ROUND(a.focal_length, 6)",
        CaptureMetadataField::Shutter => "ROUND(capture_shutter_seconds(a.exposure_time), 9)",
        CaptureMetadataField::Aperture => "ROUND(a.aperture, 3)",
        CaptureMetadataField::Iso => "a.iso",
    }
}

fn capture_metadata_valid_sql(field: CaptureMetadataField) -> &'static str {
    match field {
        CaptureMetadataField::Camera => {
            "capture_camera_label(a.camera_make, a.camera_model) IS NOT NULL"
        }
        CaptureMetadataField::Lens => "capture_lens_label(a.lens_model) IS NOT NULL",
        CaptureMetadataField::FocalLength => "a.focal_length > 0 AND ROUND(a.focal_length, 6) > 0",
        CaptureMetadataField::Shutter => {
            "capture_shutter_seconds(a.exposure_time) IS NOT NULL
             AND ROUND(capture_shutter_seconds(a.exposure_time), 9) > 0"
        }
        CaptureMetadataField::Aperture => "a.aperture > 0 AND ROUND(a.aperture, 3) > 0",
        CaptureMetadataField::Iso => "a.iso > 0",
    }
}

fn add_capture_metadata_filters(
    filter: &crate::models::CaptureMetadataFilter,
    clauses: &mut Vec<String>,
    values: &mut Vec<Value>,
) {
    add_capture_text_filter(
        clauses,
        values,
        capture_metadata_value_sql(CaptureMetadataField::Camera),
        &filter.camera,
    );
    add_capture_text_filter(
        clauses,
        values,
        capture_metadata_value_sql(CaptureMetadataField::Lens),
        &filter.lens,
    );
    add_capture_number_filter(
        clauses,
        values,
        capture_metadata_value_sql(CaptureMetadataField::FocalLength),
        &filter.focal_length,
        6,
    );
    add_capture_number_filter(
        clauses,
        values,
        capture_metadata_value_sql(CaptureMetadataField::Shutter),
        &filter.shutter,
        9,
    );
    add_capture_number_filter(
        clauses,
        values,
        capture_metadata_value_sql(CaptureMetadataField::Aperture),
        &filter.aperture,
        3,
    );
    add_capture_integer_filter(
        clauses,
        values,
        capture_metadata_value_sql(CaptureMetadataField::Iso),
        &filter.iso,
    );
}

fn add_capture_text_filter(
    clauses: &mut Vec<String>,
    values: &mut Vec<Value>,
    expression: &str,
    selected: &[String],
) {
    if selected.is_empty() {
        return;
    }
    let mut normalized = selected
        .iter()
        .filter_map(|value| normalize_capture_text(value))
        .collect::<Vec<_>>();
    normalized.sort();
    normalized.dedup();
    if normalized.is_empty() {
        clauses.push("0=1".into());
        return;
    }
    clauses.push(format!(
        "{expression} IN ({})",
        placeholders(normalized.len())
    ));
    values.extend(normalized.into_iter().map(Value::Text));
}

fn add_capture_number_filter(
    clauses: &mut Vec<String>,
    values: &mut Vec<Value>,
    expression: &str,
    selected: &[String],
    precision: u32,
) {
    if selected.is_empty() {
        return;
    }
    let mut normalized = Vec::new();
    let mut seen = HashSet::new();
    for value in selected {
        let Some(number) = value.trim().parse::<f64>().ok() else {
            continue;
        };
        let Some(number) = normalize_capture_number(number, precision) else {
            continue;
        };
        let key = capture_number_key(number, precision);
        if seen.insert(key) {
            normalized.push(number);
        }
    }
    if normalized.is_empty() {
        clauses.push("0=1".into());
        return;
    }
    clauses.push(format!(
        "{expression} IN ({})",
        placeholders(normalized.len())
    ));
    values.extend(normalized.into_iter().map(Value::Real));
}

fn add_capture_integer_filter(
    clauses: &mut Vec<String>,
    values: &mut Vec<Value>,
    expression: &str,
    selected: &[String],
) {
    if selected.is_empty() {
        return;
    }
    let mut normalized = selected
        .iter()
        .filter_map(|value| value.trim().parse::<i64>().ok())
        .filter(|value| *value > 0)
        .collect::<Vec<_>>();
    normalized.sort_unstable();
    normalized.dedup();
    if normalized.is_empty() {
        clauses.push("0=1".into());
        return;
    }
    clauses.push(format!(
        "{expression} IN ({})",
        placeholders(normalized.len())
    ));
    values.extend(normalized.into_iter().map(Value::Integer));
}

fn normalize_capture_text(value: &str) -> Option<String> {
    let normalized = value.split_whitespace().collect::<Vec<_>>().join(" ");
    (!normalized.is_empty()).then_some(normalized)
}

fn capture_camera_label(make: Option<&str>, model: Option<&str>) -> Option<String> {
    let make = make.and_then(normalize_capture_text);
    let model = model.and_then(normalize_capture_text);
    match (make, model) {
        (Some(make), Some(model)) => {
            if camera_model_includes_make(&make, &model) {
                Some(model)
            } else {
                Some(format!("{make} {model}"))
            }
        }
        (Some(make), None) => Some(make),
        (None, Some(model)) => Some(model),
        (None, None) => None,
    }
}

fn camera_model_includes_make(make: &str, model: &str) -> bool {
    let make_prefix = make
        .split_whitespace()
        .take_while(|word| {
            !matches!(
                word.trim_end_matches('.').to_ascii_lowercase().as_str(),
                "corporation" | "corp" | "inc" | "ltd" | "limited" | "company" | "co"
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let prefix = if make_prefix.is_empty() {
        make
    } else {
        &make_prefix
    };
    let Some(remainder) = model.get(..prefix.len()) else {
        return false;
    };
    if !remainder.eq_ignore_ascii_case(prefix) {
        return false;
    }
    let suffix = model[prefix.len()..].chars().next();
    suffix.is_none_or(|character| {
        character.is_whitespace() || matches!(character, '-' | '_' | '/' | ':')
    })
}

fn parse_capture_shutter_seconds(value: &str) -> Option<f64> {
    let mut value = value.trim().trim_end_matches('.').trim().to_owned();
    let lowercase = value.to_ascii_lowercase();
    for suffix in ["seconds", "second", "secs", "sec", "s"] {
        if lowercase.ends_with(suffix) {
            value.truncate(value.len().saturating_sub(suffix.len()));
            break;
        }
    }
    let compact = value.split_whitespace().collect::<String>();
    let seconds = if let Some((numerator, denominator)) = compact.split_once('/') {
        let numerator = numerator.trim().parse::<f64>().ok()?;
        let denominator = denominator.trim().parse::<f64>().ok()?;
        if denominator <= 0.0 {
            return None;
        }
        numerator / denominator
    } else {
        compact.parse::<f64>().ok()?
    };
    normalize_capture_number(seconds, 9)
}

fn normalize_capture_number(value: f64, precision: u32) -> Option<f64> {
    if !value.is_finite() || value <= 0.0 {
        return None;
    }
    let scale = 10_f64.powi(precision as i32);
    let rounded = (value * scale).round() / scale;
    (rounded.is_finite() && rounded > 0.0).then_some(rounded)
}

fn capture_number_key(value: f64, precision: u32) -> String {
    format_capture_number(value, precision)
}

fn format_capture_number(value: f64, precision: u32) -> String {
    let rounded = normalize_capture_number(value, precision).unwrap_or(value);
    let mut formatted = format!("{:.*}", precision as usize, rounded);
    if formatted.contains('.') {
        while formatted.ends_with('0') {
            formatted.pop();
        }
        if formatted.ends_with('.') {
            formatted.pop();
        }
    }
    formatted
}

fn format_capture_shutter_label(seconds: f64) -> String {
    if seconds >= 1.0 {
        return format!("{} s", format_capture_number(seconds, 9));
    }
    let reciprocal = 1.0 / seconds;
    let denominator = reciprocal.round();
    if denominator >= 2.0
        && denominator <= f64::from(u32::MAX)
        && ((1.0 / denominator) - seconds).abs() <= 0.000_000_001
    {
        format!("1/{} s", denominator as u32)
    } else {
        format!("{} s", format_capture_number(seconds, 9))
    }
}

const ASSET_GROUP_MISSING_KEY: &str = "__missing__";

fn asset_group_ctes(query: &AssetQuery, group_by: AssetGroupBy) -> (String, Vec<Value>) {
    let (where_sql, values) = asset_filter_sql(query);
    let matching_assets = format!(
        "matching_assets AS (
            SELECT DISTINCT a.id
            FROM assets a
            LEFT JOIN tone_features tf ON tf.asset_id=a.id
            LEFT JOIN color_features cf ON cf.asset_id=a.id
            WHERE {where_sql}
        )"
    );
    let group_values = match group_by {
        AssetGroupBy::PrimaryCategory => scalar_group_values_cte(&primary_category_expression()),
        AssetGroupBy::Tone => {
            scalar_group_values_cte(&effective_scalar_expression(FIELD_TONE, "tf.tone_label"))
        }
        AssetGroupBy::SaturationLevel => scalar_group_values_cte(&effective_scalar_expression(
            FIELD_SATURATION_LEVEL,
            "cf.saturation_label",
        )),
        AssetGroupBy::Rating => scalar_group_values_cte("a.rating"),
        AssetGroupBy::AuxiliaryTag => auxiliary_group_values_cte(),
        AssetGroupBy::DominantColor => dominant_color_group_values_cte(),
    };
    (format!("{matching_assets}, {group_values}"), values)
}

fn scalar_group_values_cte(expression: &str) -> String {
    format!(
        "group_values AS (
            SELECT matched.id AS asset_id,
                   CASE WHEN ({expression}) IS NULL OR CAST(({expression}) AS TEXT)=''
                        THEN {missing_key}
                        ELSE CAST(({expression}) AS TEXT) END AS group_key
            FROM matching_assets matched
            JOIN assets a ON a.id=matched.id
            LEFT JOIN tone_features tf ON tf.asset_id=a.id
            LEFT JOIN color_features cf ON cf.asset_id=a.id
        )",
        missing_key = sql_literal(ASSET_GROUP_MISSING_KEY),
    )
}

fn primary_category_expression() -> String {
    let active_ids = active_primary_category_sql_ids();
    let raw_manual = format!(
        "(SELECT json_extract(mco.value_json, '$')
         FROM manual_classification_overrides mco
         WHERE mco.asset_id=a.id AND mco.field={})",
        sql_literal(FIELD_PRIMARY_CATEGORY),
    );
    let canonical_manual = canonical_topic_case(&raw_manual);
    let auto_expression = auto_primary_category_expression();
    format!(
        "CASE WHEN {raw_manual} IS NOT NULL THEN
             CASE WHEN {canonical_manual} IN ({active_ids}) THEN {canonical_manual}
                  ELSE 'photo_other' END
         ELSE {auto_expression} END"
    )
}

fn active_primary_category_sql_ids() -> String {
    crate::topics::ACTIVE_TOPIC_IDS
        .iter()
        .map(|id| sql_literal(id))
        .chain(std::iter::once(sql_literal("photo_other")))
        .collect::<Vec<_>>()
        .join(",")
}

fn auto_primary_category_expression() -> String {
    auto_primary_category_expression_with_profile(&active_siglip2_profile_compatible_sql())
}

/// `profile_predicate` does not depend on the asset row, so bulk callers can
/// hoist it into a CTE and evaluate it once per batch instead of once per row.
fn auto_primary_category_expression_with_profile(profile_predicate: &str) -> String {
    let active_ids = crate::topics::ACTIVE_TOPIC_IDS
        .iter()
        .map(|id| sql_literal(id))
        .collect::<Vec<_>>()
        .join(",");
    let evidence = topic_result_exists_sql_for_asset("a");
    let primary = topic_primary_label_sql(&active_ids);
    format!(
        "CASE WHEN a.semantic_status='completed' AND {profile_predicate} THEN
             CASE WHEN {evidence} THEN COALESCE({primary}, 'photo_other')
                  ELSE NULL END
         ELSE NULL END",
        profile_predicate = profile_predicate,
        evidence = evidence,
        primary = primary,
    )
}

/// Identity of the active topic model: the registered `semantic_models` row
/// when present, otherwise the historical SigLIP 2 Base identity. Every
/// semantic read matches stored rows against this identity instead of a
/// hardcoded profile, so switching the bundled topic model needs no SQL edits;
/// the app registers the loaded profile as soon as its runtime is prepared.
fn active_topic_model_identity_sql() -> (String, String, String) {
    (
        active_semantic_model_sql("name", SIGLIP2_MODEL_NAME),
        active_semantic_model_sql("version", SIGLIP2_MODEL_VERSION),
        active_semantic_model_sql("analysis_version", SIGLIP2_ANALYSIS_VERSION),
    )
}

/// True when the active topic model is one of the bundled profiles.
fn active_siglip2_profile_compatible_sql() -> String {
    let (active_model_name, active_model_version, active_analysis_version) =
        active_topic_model_identity_sql();
    let profiles = [
        crate::semantic::TopicModelKind::Siglip2Base,
        crate::semantic::TopicModelKind::Siglip2So400m14_384,
    ];
    let names = profiles
        .iter()
        .map(|profile| sql_literal(profile.model_name()))
        .collect::<Vec<_>>()
        .join(",");
    let versions = profiles
        .iter()
        .map(|profile| sql_literal(profile.version()))
        .collect::<Vec<_>>()
        .join(",");
    let analyses = profiles
        .iter()
        .map(|profile| sql_literal(profile.analysis_version()))
        .chain(std::iter::once(sql_literal(
            SIGLIP2_LEGACY_ANALYSIS_VERSION_V6,
        )))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "({active_model_name} IN ({names}) AND {active_model_version} IN ({versions}) AND {active_analysis_version} IN ({analyses}))"
    )
}

/// Evidence/labels/embedding written by the currently active topic model.
fn topic_result_exists_sql_for_asset_current(asset_alias: &str) -> String {
    let (name, version, analysis) = active_topic_model_identity_sql();
    format!(
        "(EXISTS(SELECT 1 FROM semantic_evidence evidence
                WHERE evidence.asset_id={asset_alias}.id
                  AND evidence.model_name={name}
                  AND evidence.model_version={version}
                  AND evidence.analysis_version={analysis}
                  AND evidence.taxonomy_version={taxonomy}
                  AND evidence.source_fingerprint={asset_alias}.fingerprint
                  AND evidence.category_group='topic_candidate')
          OR EXISTS(SELECT 1 FROM semantic_labels label
                    WHERE label.asset_id={asset_alias}.id
                      AND label.model_name={name}
                      AND label.model_version={version}
                      AND label.analysis_version={analysis}
                      AND label.taxonomy_version={taxonomy}
                      AND label.source_fingerprint={asset_alias}.fingerprint
                      AND label.category_group='scene' AND label.is_primary=1
                      AND label.is_manual=0)
          OR EXISTS(SELECT 1 FROM semantic_embeddings embedding
                    WHERE embedding.asset_id={asset_alias}.id
                      AND embedding.model_name={name}
                      AND embedding.model_version={version}
                      AND embedding.analysis_version={analysis}
                      AND embedding.taxonomy_version={taxonomy}
                      AND embedding.source_fingerprint={asset_alias}.fingerprint
                      AND embedding.dimensions>0
                      AND length(embedding.vector_blob)=embedding.dimensions*4))",
        asset_alias = asset_alias,
        taxonomy = sql_literal(TAXONOMY_VERSION),
    )
}

/// Rows from the retired SigLIP 2 Base v6 taxonomy. They carry the Base model
/// identity, so they disappear as soon as another profile becomes active.
fn topic_result_exists_sql_for_asset_legacy(asset_alias: &str) -> String {
    format!(
        "(EXISTS(SELECT 1 FROM semantic_evidence evidence
                WHERE evidence.asset_id={asset_alias}.id
                  AND evidence.model_name={model_name}
                  AND evidence.model_version={model_version}
                  AND evidence.analysis_version={analysis_version}
                  AND evidence.taxonomy_version={taxonomy_version}
                  AND evidence.source_fingerprint={asset_alias}.fingerprint
                  AND evidence.category_group='topic_candidate')
          OR EXISTS(SELECT 1 FROM semantic_labels label
                    WHERE label.asset_id={asset_alias}.id
                      AND label.model_name={model_name}
                      AND label.model_version={model_version}
                      AND label.analysis_version={analysis_version}
                      AND label.taxonomy_version={taxonomy_version}
                      AND label.source_fingerprint={asset_alias}.fingerprint
                      AND label.category_group='scene' AND label.is_primary=1
                      AND label.is_manual=0))",
        asset_alias = asset_alias,
        model_name = sql_literal(SIGLIP2_MODEL_NAME),
        model_version = sql_literal(SIGLIP2_MODEL_VERSION),
        analysis_version = sql_literal(SIGLIP2_LEGACY_ANALYSIS_VERSION_V6),
        taxonomy_version = sql_literal(SIGLIP2_LEGACY_TAXONOMY_VERSION_V6),
    )
}

fn topic_result_exists_sql_for_asset(asset_alias: &str) -> String {
    format!(
        "({} OR {})",
        topic_result_exists_sql_for_asset_current(asset_alias),
        topic_result_exists_sql_for_asset_legacy(asset_alias)
    )
}

fn has_semantic_result_for_current_source(asset_alias: &str) -> String {
    format!(
        "({} AND {})",
        active_siglip2_profile_compatible_sql(),
        topic_result_exists_sql_for_asset(asset_alias)
    )
}

fn topic_primary_label_sql(active_ids: &str) -> String {
    let (name, version, analysis) = active_topic_model_identity_sql();
    let canonical_label = canonical_topic_case("sl.label");
    let current = format!(
        "(SELECT {canonical_label} FROM semantic_labels sl
         WHERE sl.asset_id=a.id AND sl.source_fingerprint=a.fingerprint
           AND sl.is_manual=0 AND sl.is_primary=1
           AND sl.category_group='scene'
           AND sl.model_name={name}
           AND sl.model_version={version}
           AND sl.analysis_version={analysis}
           AND sl.taxonomy_version={taxonomy}
           AND {canonical_label} IN ({active_ids})
         ORDER BY sl.similarity DESC, sl.label ASC LIMIT 1)",
        taxonomy = sql_literal(TAXONOMY_VERSION),
    );
    let legacy = format!(
        "(SELECT {canonical_label} FROM semantic_labels sl
         WHERE sl.asset_id=a.id AND sl.source_fingerprint=a.fingerprint
           AND sl.is_manual=0 AND sl.is_primary=1
           AND sl.category_group='scene'
           AND sl.model_name={model_name}
           AND sl.model_version={model_version}
           AND sl.analysis_version={analysis_version}
           AND sl.taxonomy_version={taxonomy_version}
           AND {canonical_label} IN ({active_ids})
         ORDER BY sl.similarity DESC, sl.label ASC LIMIT 1)",
        model_name = sql_literal(SIGLIP2_MODEL_NAME),
        model_version = sql_literal(SIGLIP2_MODEL_VERSION),
        analysis_version = sql_literal(SIGLIP2_LEGACY_ANALYSIS_VERSION_V6),
        taxonomy_version = sql_literal(SIGLIP2_LEGACY_TAXONOMY_VERSION_V6),
    );
    format!("COALESCE({current}, {legacy})")
}

fn canonical_topic_case(expression: &str) -> String {
    let mappings = [
        ("person", "photo_portrait"),
        ("portrait", "photo_portrait"),
        ("landscape", "photo_landscape"),
        ("street", "photo_street"),
        ("photo_urban", "photo_street"),
        ("architecture", "photo_architecture"),
        ("product", "photo_still_life"),
        ("still_life", "photo_still_life"),
        ("photo_food", "photo_still_life"),
        ("photo_commercial", "photo_still_life"),
        ("animal", "photo_wildlife"),
        ("plant", "photo_macro"),
        ("photo_plant", "photo_macro"),
        ("vehicle", "photo_vehicle"),
        ("photo_transport", "photo_vehicle"),
        ("abstract", "photo_abstract"),
    ];
    let arms = mappings
        .iter()
        .map(|(alias, canonical)| {
            format!(
                "WHEN {} THEN {}",
                sql_literal(alias),
                sql_literal(canonical)
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!("CASE {expression} {arms} ELSE {expression} END")
}

fn canonical_subject_case(expression: &str) -> String {
    let arms = [
        ("person", "single_person"),
        ("portrait", "single_person"),
        ("group", "multiple_people"),
        ("pet", "animal"),
    ]
    .iter()
    .map(|(alias, canonical)| {
        format!(
            "WHEN {} THEN {}",
            sql_literal(alias),
            sql_literal(canonical)
        )
    })
    .collect::<Vec<_>>()
    .join(" ");
    format!("CASE {expression} {arms} ELSE {expression} END")
}

fn subject_version_compatibility_sql(alias: &str) -> String {
    format!(
        "(({alias}.analysis_version={current_analysis}
           AND {alias}.taxonomy_version={current_taxonomy})
          OR ({alias}.analysis_version={legacy_analysis}
              AND {alias}.taxonomy_version={legacy_taxonomy}))",
        current_analysis = sql_literal(SUBJECT_ANALYSIS_VERSION),
        current_taxonomy = sql_literal(SUBJECT_TAXONOMY_VERSION),
        legacy_analysis = sql_literal(SUBJECT_LEGACY_ANALYSIS_VERSION),
        legacy_taxonomy = sql_literal(SUBJECT_LEGACY_TAXONOMY_VERSION),
    )
}

fn auxiliary_group_values_cte() -> String {
    let active_model_name = active_semantic_model_sql("name", SIGLIP2_MODEL_NAME);
    let active_model_version = active_semantic_model_sql("version", SIGLIP2_MODEL_VERSION);
    let active_analysis_version =
        active_semantic_model_sql("analysis_version", SIGLIP2_ANALYSIS_VERSION);
    let label_case = canonical_subject_case("sl.label");
    let subject_label_case = canonical_subject_case("subject.label");
    let stored_tag_case = canonical_subject_case("manual_tag.tag_id");
    let removed_tag_case = canonical_subject_case("removed_tag.tag_id");
    let subject_version_compatibility = subject_version_compatibility_sql("subject");
    format!(
        "raw_auxiliary_tags(asset_id, tag_id) AS (
            SELECT matched.id, {label_case}
            FROM matching_assets matched
            JOIN assets a ON a.id=matched.id
            JOIN semantic_labels sl
              ON sl.asset_id=a.id AND sl.source_fingerprint=a.fingerprint
            WHERE sl.is_primary=0 AND sl.category_group='subject'
              AND sl.model_name={active_model_name}
              AND sl.model_version={active_model_version}
              AND sl.analysis_version={active_analysis_version}
              AND sl.taxonomy_version={semantic_taxonomy}
            UNION
            SELECT matched.id, {subject_label_case}
            FROM matching_assets matched
            JOIN assets a ON a.id=matched.id
            JOIN subject_labels subject
              ON subject.asset_id=a.id AND subject.source_fingerprint=a.fingerprint
            WHERE subject.model_name={subject_model_name}
              AND subject.model_version={subject_model_version}
              AND {subject_version_compatibility}
            UNION
            SELECT manual_tag.asset_id, {stored_tag_case}
            FROM manual_tag_overrides manual_tag
            JOIN matching_assets matched ON matched.id=manual_tag.asset_id
            WHERE manual_tag.state='add'
        ),
        effective_auxiliary_tags(asset_id, tag_id) AS (
            SELECT DISTINCT raw.asset_id, raw.tag_id
            FROM raw_auxiliary_tags raw
            WHERE raw.tag_id IS NOT NULL AND raw.tag_id<>''
              AND NOT EXISTS(
                  SELECT 1 FROM manual_tag_overrides removed_tag
                  WHERE removed_tag.asset_id=raw.asset_id AND removed_tag.state='remove'
                    AND {removed_tag_case}=raw.tag_id
              )
        ),
        group_values AS (
            SELECT asset_id, tag_id AS group_key FROM effective_auxiliary_tags
            UNION ALL
            SELECT matched.id, {missing_key}
            FROM matching_assets matched
            WHERE NOT EXISTS(
                SELECT 1 FROM effective_auxiliary_tags effective
                WHERE effective.asset_id=matched.id
            )
        )",
        semantic_taxonomy = sql_literal(TAXONOMY_VERSION),
        subject_model_name = sql_literal(SUBJECT_MODEL_NAME),
        subject_model_version = sql_literal(SUBJECT_MODEL_VERSION),
        subject_version_compatibility = subject_version_compatibility,
        missing_key = sql_literal(ASSET_GROUP_MISSING_KEY),
    )
}

fn dominant_color_group_values_cte() -> String {
    format!(
        "color_palette_items(asset_id, category, area_coverage, palette_index) AS (
            SELECT matched.id,
                   CASE WHEN palette.type='object'
                        THEN json_extract(palette.value, '$.category')
                        ELSE palette.value END,
                   CASE WHEN palette.type='object'
                        THEN COALESCE(CAST(json_extract(palette.value, '$.areaCoverage') AS REAL), 1.0)
                        ELSE 1.0 END,
                   CAST(palette.key AS INTEGER)
            FROM matching_assets matched
            JOIN assets a ON a.id=matched.id
            LEFT JOIN color_features cf ON cf.asset_id=a.id
            JOIN json_each(
                COALESCE(
                    (SELECT mco.value_json FROM manual_classification_overrides mco
                     WHERE mco.asset_id=a.id AND mco.field={field}),
                    CASE
                        WHEN json_type(cf.dominant_colors_json, '$.coveragePalette')='array'
                         AND json_array_length(cf.dominant_colors_json, '$.coveragePalette')>0
                        THEN json_extract(cf.dominant_colors_json, '$.coveragePalette')
                        ELSE json_array(cf.dominant_color_category)
                    END
                )
            ) palette
        ),
        ranked_color_values AS (
            SELECT asset_id, category, area_coverage,
                   SUM(CASE WHEN area_coverage>={minimum_area} THEN 1 ELSE 0 END)
                       OVER (PARTITION BY asset_id) AS meaningful_count,
                   ROW_NUMBER() OVER (
                       PARTITION BY asset_id,
                           CASE WHEN area_coverage>={minimum_area} THEN 1 ELSE 0 END
                       ORDER BY palette_index ASC
                   ) AS palette_rank
            FROM color_palette_items
            WHERE category IS NOT NULL AND CAST(category AS TEXT)<>''
        ),
        effective_color_values(asset_id, category) AS (
            SELECT DISTINCT asset_id, category
            FROM ranked_color_values
            WHERE (meaningful_count>0 AND area_coverage>={minimum_area} AND palette_rank<=2)
               OR (meaningful_count=0 AND palette_rank=1)
        ),
        group_values AS (
            SELECT asset_id, category AS group_key FROM effective_color_values
            UNION ALL
            SELECT matched.id, {missing_key}
            FROM matching_assets matched
            WHERE NOT EXISTS(
                SELECT 1 FROM effective_color_values color
                WHERE color.asset_id=matched.id
            )
        )",
        field = sql_literal(FIELD_DOMINANT_COLOR_CATEGORY),
        minimum_area = crate::imaging::MIN_MAIN_COLOR_AREA,
        missing_key = sql_literal(ASSET_GROUP_MISSING_KEY),
    )
}

fn legacy_topic_filter_aliases(canonical_id: &str) -> &'static [&'static str] {
    match canonical_id {
        "photo_portrait" => &["person", "portrait"],
        "photo_landscape" => &["landscape"],
        "photo_street" => &["street", "photo_urban"],
        "photo_architecture" => &["architecture"],
        "photo_still_life" => &["product", "still_life", "photo_food", "photo_commercial"],
        "photo_wildlife" => &["animal"],
        "photo_macro" => &["plant", "photo_plant"],
        "photo_vehicle" => &["vehicle", "photo_transport"],
        "photo_abstract" => &["abstract"],
        _ => &[],
    }
}

fn legacy_subject_filter_aliases(canonical_id: &str) -> &'static [&'static str] {
    match canonical_id {
        "single_person" => &["person", "portrait"],
        "multiple_people" => &["group"],
        "other_animal" => &["animal", "pet"],
        // Retired canonical ids keep their own pre-migration aliases so rows
        // written by the 10-tag taxonomy stay filterable before re-analysis.
        "animal" => &["pet"],
        "other_vehicle" => &["vehicle"],
        "plant" => &["potted_plant"],
        _ => &[],
    }
}

fn semantic_subject_label_compatibility_sql(alias: &str) -> String {
    format!(
        "({alias}.model_name={model_name} AND {alias}.model_version={model_version}
          AND (({alias}.analysis_version={analysis_v7}
                AND {alias}.taxonomy_version={taxonomy_v7})
               OR ({alias}.analysis_version={analysis_v6}
                   AND {alias}.taxonomy_version={taxonomy_v6})))",
        model_name = sql_literal(SIGLIP2_MODEL_NAME),
        model_version = sql_literal(SIGLIP2_MODEL_VERSION),
        analysis_v7 = sql_literal(SIGLIP2_ANALYSIS_VERSION),
        taxonomy_v7 = sql_literal(TAXONOMY_VERSION),
        analysis_v6 = sql_literal(SIGLIP2_LEGACY_ANALYSIS_VERSION_V6),
        taxonomy_v6 = sql_literal(SIGLIP2_LEGACY_TAXONOMY_VERSION_V6),
    )
}

fn recognized_subject_label_sql(expression: &str) -> String {
    const SUBJECT_IDS: [&str; 14] = [
        "single_person",
        "multiple_people",
        "cat",
        "dog",
        "bird",
        "other_animal",
        "car",
        "bicycle",
        "other_vehicle",
        "food",
        "plant",
        // Retired 10-tag ids: still recognized so pre-migration rows never
        // fall into the 未知 filter before they are re-analysed.
        "animal",
        "vehicle",
        "potted_plant",
    ];
    let canonical = canonical_subject_case(expression);
    let ids = SUBJECT_IDS
        .iter()
        .map(|id| sql_literal(id))
        .collect::<Vec<_>>()
        .join(", ");
    format!("{canonical} IN ({ids})")
}

fn subject_tag_filter_sql(tag_id: &str) -> String {
    let requested_tag = canonical_subject_case(&sql_literal(tag_id));
    let semantic_label = canonical_subject_case("sl.label");
    let subject_label = canonical_subject_case("subject.label");
    let removed_tag = canonical_subject_case("remove_tag.tag_id");
    let semantic_profile = semantic_subject_label_compatibility_sql("sl");
    format!(
        "(EXISTS(SELECT 1 FROM manual_tag_overrides add_tag
                WHERE add_tag.asset_id=a.id AND add_tag.state='add'
                  AND {add_tag}=({requested_tag}))
         OR EXISTS(SELECT 1 FROM semantic_labels sl
                   WHERE sl.asset_id=a.id AND sl.source_fingerprint=a.fingerprint
                     AND sl.is_manual=0 AND sl.is_primary=0
                     AND sl.category_group='subject'
                     AND {semantic_profile}
                     AND {semantic_label}=({requested_tag})
                     AND NOT EXISTS(SELECT 1 FROM manual_tag_overrides remove_tag
                                    WHERE remove_tag.asset_id=a.id AND remove_tag.state='remove'
                                      AND {removed_tag}={semantic_label}))
         OR EXISTS(SELECT 1 FROM subject_labels subject
                   WHERE subject.asset_id=a.id AND subject.source_fingerprint=a.fingerprint
                     AND subject.model_name={subject_model_name}
                     AND subject.model_version={subject_model_version}
                     AND {subject_version_compatibility}
                     AND {subject_label}=({requested_tag})
                     AND NOT EXISTS(SELECT 1 FROM manual_tag_overrides remove_tag
                                    WHERE remove_tag.asset_id=a.id AND remove_tag.state='remove'
                                      AND {removed_tag}={subject_label})))",
        add_tag = canonical_subject_case("add_tag.tag_id"),
        requested_tag = requested_tag,
        semantic_profile = semantic_profile,
        semantic_label = semantic_label,
        removed_tag = removed_tag,
        subject_model_name = sql_literal(SUBJECT_MODEL_NAME),
        subject_model_version = sql_literal(SUBJECT_MODEL_VERSION),
        subject_version_compatibility = subject_version_compatibility_sql("subject"),
        subject_label = subject_label,
    )
}

fn subject_unknown_filter_sql() -> String {
    let semantic_label = canonical_subject_case("sl.label");
    let subject_label = canonical_subject_case("subject.label");
    let removed_tag = canonical_subject_case("remove_tag.tag_id");
    let recognized_semantic_label = recognized_subject_label_sql("sl.label");
    let recognized_subject_label = recognized_subject_label_sql("subject.label");
    let semantic_profile = semantic_subject_label_compatibility_sql("sl");
    format!(
        "(EXISTS(SELECT 1 FROM subject_analysis_runs sar
                WHERE sar.asset_id=a.id AND sar.source_fingerprint=a.fingerprint
                  AND sar.model_name={subject_model_name}
                  AND sar.model_version={subject_model_version}
                  AND {subject_run_version_compatibility}
                  AND sar.status='completed')
         AND NOT EXISTS(SELECT 1 FROM semantic_labels sl
                        WHERE sl.asset_id=a.id AND sl.source_fingerprint=a.fingerprint
                          AND sl.is_manual=0 AND sl.is_primary=0
                          AND sl.category_group='subject'
                          AND {semantic_profile}
                          AND {recognized_semantic_label}
                          AND NOT EXISTS(SELECT 1 FROM manual_tag_overrides remove_tag
                                         WHERE remove_tag.asset_id=a.id AND remove_tag.state='remove'
                                           AND {removed_tag}={semantic_label}))
         AND NOT EXISTS(SELECT 1 FROM subject_labels subject
                        WHERE subject.asset_id=a.id AND subject.source_fingerprint=a.fingerprint
                          AND subject.model_name={subject_model_name}
                          AND subject.model_version={subject_model_version}
                          AND {subject_label_version_compatibility}
                          AND {recognized_subject_label}
                          AND NOT EXISTS(SELECT 1 FROM manual_tag_overrides remove_tag
                                         WHERE remove_tag.asset_id=a.id AND remove_tag.state='remove'
                                           AND {removed_tag}={subject_label}))
         AND NOT EXISTS(SELECT 1 FROM manual_tag_overrides add_tag
                        WHERE add_tag.asset_id=a.id AND add_tag.state='add'))",
        subject_model_name = sql_literal(SUBJECT_MODEL_NAME),
        subject_model_version = sql_literal(SUBJECT_MODEL_VERSION),
        subject_run_version_compatibility = subject_version_compatibility_sql("sar"),
        semantic_profile = semantic_profile,
        recognized_semantic_label = recognized_semantic_label,
        semantic_label = semantic_label,
        removed_tag = removed_tag,
        subject_label_version_compatibility = subject_version_compatibility_sql("subject"),
        subject_label = subject_label,
        recognized_subject_label = recognized_subject_label,
    )
}

fn effective_scalar_expression(field: &str, auto_expression: &str) -> String {
    format!(
        "COALESCE((SELECT json_extract(mco.value_json, '$')
                   FROM manual_classification_overrides mco
                   WHERE mco.asset_id=a.id AND mco.field={}), {})",
        sql_literal(field),
        auto_expression,
    )
}

fn add_palette_filter(clauses: &mut Vec<String>, values: &mut Vec<Value>, selected: &[String]) {
    if selected.is_empty() {
        return;
    }
    let expression = format!(
        "EXISTS(SELECT 1 FROM json_each(
            COALESCE(
                (SELECT mco.value_json FROM manual_classification_overrides mco
                 WHERE mco.asset_id=a.id AND mco.field='{}'),
                CASE
                    WHEN json_type(cf.dominant_colors_json, '$.coveragePalette')='array'
                         AND json_array_length(cf.dominant_colors_json, '$.coveragePalette') > 0
                    THEN json_extract(cf.dominant_colors_json, '$.coveragePalette')
                    ELSE json_array(cf.dominant_color_category)
                END
            )
        ) palette WHERE CASE
            WHEN palette.type='object' THEN json_extract(palette.value, '$.category')
            ELSE palette.value
        END IN ({})
        AND (palette.type <> 'object'
             OR COALESCE(CAST(json_extract(palette.value, '$.areaCoverage') AS REAL), 1.0) >= ?))",
        FIELD_DOMINANT_COLOR_CATEGORY,
        placeholders(selected.len()),
    );
    clauses.push(expression);
    values.extend(selected.iter().cloned().map(Value::Text));
    values.push(Value::Real(crate::imaging::MIN_MAIN_COLOR_AREA));
}

fn add_hue_range_filter(
    clauses: &mut Vec<String>,
    values: &mut Vec<Value>,
    center: Option<f64>,
    width: Option<f64>,
    strictness: Option<f64>,
) {
    let (Some(center), Some(width)) = (center, width) else {
        return;
    };
    if !center.is_finite() || !width.is_finite() {
        return;
    }

    clauses.push(
        "color_hue_palette_matches(
            cf.dominant_colors_json, cf.hue_histogram_json,
            cf.dominant_color_rgb, cf.dominant_color_coverage,
            cf.dominant_color_category,
            ?, ?, ?
         )=1"
        .into(),
    );
    values.push(Value::Real(center));
    values.push(Value::Real(width));
    values.push(Value::Real(
        strictness.unwrap_or(DEFAULT_COLOR_HUE_STRICTNESS),
    ));
}

const DEFAULT_COLOR_HUE_STRICTNESS: f64 = 0.5;
const MIN_COLOR_HUE_AREA: f64 = 0.04;
const MAX_COLOR_HUE_AREA: f64 = 0.32;
const MAX_COLOR_HUE_ANGLE_TOLERANCE: f64 = 20.0;
const MIN_COLOR_HUE_ANGLE_TOLERANCE: f64 = 2.0;
const MIN_PROMINENT_HUE_AREA: f64 = 0.06;
const MIN_PROMINENT_HUE_SALIENCY_RATIO: f64 = 1.0;
const MIN_PROMINENT_HUE_LOCAL_CONTRAST: f64 = 0.08;
const MIN_PROMINENT_HUE_SPATIAL_COHERENCE: f64 = 0.55;
const MAX_PROMINENT_HUE_RANK: u8 = 2;
const MAX_PALETTE_JSON_BYTES: usize = 16 * 1024;
const LEGACY_DOMINANT_COLOR_AREA_FACTOR: f64 = 0.25;
const STRICT_COLOR_HUE_MAIN_THRESHOLD: f64 = 0.8;

fn color_hue_match_threshold(strictness: Option<f64>) -> f64 {
    let normalized = normalized_color_hue_strictness(strictness);
    MIN_COLOR_HUE_AREA + (MAX_COLOR_HUE_AREA - MIN_COLOR_HUE_AREA) * normalized
}

fn normalized_color_hue_strictness(strictness: Option<f64>) -> f64 {
    strictness
        .filter(|value| value.is_finite())
        .unwrap_or(DEFAULT_COLOR_HUE_STRICTNESS)
        .clamp(0.0, 1.0)
}

fn normalize_hue(value: f64) -> f64 {
    value.rem_euclid(360.0)
}

fn circular_distance(left: f64, right: f64) -> f64 {
    let difference = (left - right).abs().rem_euclid(360.0);
    difference.min(360.0 - difference)
}

#[derive(Clone, Copy, Debug)]
struct HuePaletteCandidate {
    rgb: [u8; 3],
    is_chromatic: bool,
    rank: Option<u8>,
    area_coverage: f64,
    saliency_coverage: Option<f64>,
    local_contrast: Option<f64>,
    chroma: f64,
    spatial_coherence: Option<f64>,
}

#[allow(clippy::too_many_arguments)]
fn color_hue_palette_matches(
    palette_json: Option<&str>,
    hue_histogram_json: Option<&str>,
    dominant_color_rgb: Option<&str>,
    dominant_color_coverage: Option<f64>,
    dominant_color_category: Option<&str>,
    center: Option<f64>,
    width: Option<f64>,
    strictness: Option<f64>,
) -> bool {
    let (Some(center), Some(width)) = (center, width) else {
        return false;
    };
    if !center.is_finite() || !width.is_finite() {
        return false;
    }

    let strictness = normalized_color_hue_strictness(strictness);
    let center = normalize_hue(center);
    let half_width = width.clamp(15.0, 330.0) / 2.0;
    let angle_tolerance = MAX_COLOR_HUE_ANGLE_TOLERANCE
        + (MIN_COLOR_HUE_ANGLE_TOLERANCE - MAX_COLOR_HUE_ANGLE_TOLERANCE) * strictness;
    let allowed_distance = half_width + angle_tolerance;
    let area_threshold = color_hue_match_threshold(Some(strictness));

    let parsed = parse_palette_json(palette_json);
    let mut coverage_candidates = parsed
        .as_ref()
        .map(|value| palette_candidates(value, "coveragePalette"))
        .unwrap_or_default();
    let prominent_candidates = parsed
        .as_ref()
        .map(|value| palette_candidates(value, "prominentPalette"))
        .unwrap_or_default();

    if coverage_candidates.is_empty()
        && let Some(value) = parsed.as_ref()
    {
        let legacy_values = match value {
            serde_json::Value::Array(values) => Some(values),
            serde_json::Value::Object(object) => object
                .get("colors")
                .or_else(|| object.get("palette"))
                .and_then(serde_json::Value::as_array),
            _ => None,
        };
        if let Some(values) = legacy_values {
            coverage_candidates = deduplicate_palette_candidates(
                values
                    .iter()
                    .take(16)
                    .filter_map(|candidate| palette_candidate(candidate, None))
                    .collect(),
            );
        }
    }

    let coverage_candidates = deduplicate_palette_candidates(coverage_candidates);
    let mut matched_area = 0.0;
    let mut matched_area_color_count = 0;
    for candidate in &coverage_candidates {
        if candidate.is_chromatic
            && color_hue(candidate.rgb)
                .is_some_and(|hue| circular_distance(center, hue) <= allowed_distance)
        {
            matched_area += candidate.area_coverage;
            matched_area_color_count += 1;
        }
    }
    matched_area = matched_area.clamp(0.0, 1.0);

    let main_color_matches = coverage_candidates.first().is_some_and(|candidate| {
        candidate.is_chromatic
            && color_hue(candidate.rgb)
                .is_some_and(|hue| circular_distance(center, hue) <= allowed_distance)
    });

    // Keep emphasis as its own candidate-based alternative; never add its
    // weighted saliency or area to the coverage palette's measured area.
    let accent_only_match = strictness < STRICT_COLOR_HUE_MAIN_THRESHOLD
        && deduplicate_palette_candidates(prominent_candidates)
            .iter()
            .any(|candidate| {
                candidate.is_chromatic
                    && color_hue(candidate.rgb)
                        .is_some_and(|hue| circular_distance(center, hue) <= allowed_distance)
                    && prominent_hue_candidate_is_meaningful(candidate)
            });

    let structured_palette = parsed.as_ref().is_some_and(|value| {
        value.as_object().is_some_and(|object| {
            object.contains_key("coveragePalette") || object.contains_key("prominentPalette")
        })
    });
    let area_match = matched_area_color_count > 0
        && matched_area >= area_threshold
        && (strictness < STRICT_COLOR_HUE_MAIN_THRESHOLD || main_color_matches);

    if structured_palette {
        return area_match || accent_only_match;
    }

    if !coverage_candidates.is_empty() {
        return area_match;
    }

    legacy_color_hue_match(
        hue_histogram_json,
        dominant_color_rgb,
        dominant_color_coverage,
        dominant_color_category,
        center,
        allowed_distance,
        area_threshold,
        strictness,
    )
}

fn prominent_hue_candidate_is_meaningful(candidate: &HuePaletteCandidate) -> bool {
    candidate
        .rank
        .is_some_and(|rank| (1..=MAX_PROMINENT_HUE_RANK).contains(&rank))
        && candidate.area_coverage >= MIN_PROMINENT_HUE_AREA
        && (candidate.saliency_coverage.is_some_and(|saliency| {
            saliency >= candidate.area_coverage * MIN_PROMINENT_HUE_SALIENCY_RATIO
        }) || candidate
            .local_contrast
            .is_some_and(|contrast| contrast >= MIN_PROMINENT_HUE_LOCAL_CONTRAST))
        && candidate
            .spatial_coherence
            .is_some_and(|coherence| coherence >= MIN_PROMINENT_HUE_SPATIAL_COHERENCE)
}

fn parse_palette_json(palette_json: Option<&str>) -> Option<serde_json::Value> {
    let palette_json = palette_json?;
    if palette_json.len() > MAX_PALETTE_JSON_BYTES {
        return None;
    }
    serde_json::from_str(palette_json).ok()
}

fn coverage_palette_color_entries(
    palette_json: Option<&str>,
    category: SortColorCategory,
) -> Option<Vec<(f64, Option<[u8; 3]>)>> {
    let palette = parse_palette_json(palette_json)?;
    let candidates = palette.get("coveragePalette")?.as_array()?;
    let mut entries = Vec::new();
    for candidate in candidates.iter().take(16) {
        let Some(object) = candidate.as_object() else {
            continue;
        };
        let matches_category = object
            .get("category")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|value| value.eq_ignore_ascii_case(category.as_sql_value()));
        if !matches_category {
            continue;
        }
        let Some(area_coverage) = object
            .get("areaCoverage")
            .and_then(serde_json::Value::as_f64)
            .filter(|value| value.is_finite() && *value > 0.0 && *value <= 1.0)
        else {
            continue;
        };
        let color = object
            .get("color")
            .and_then(serde_json::Value::as_str)
            .and_then(parse_hex_rgb);
        entries.push((area_coverage, color));
    }
    Some(entries)
}

fn color_palette_category_area(
    palette_json: Option<&str>,
    category: SortColorCategory,
) -> Option<f64> {
    let area = coverage_palette_color_entries(palette_json, category)?
        .into_iter()
        .map(|(area, _)| area)
        .sum::<f64>();
    (area.is_finite() && area > 0.0).then_some(area.min(1.0))
}

fn color_palette_category_saturation(
    palette_json: Option<&str>,
    category: SortColorCategory,
) -> Option<f64> {
    let mut total_area = 0.0;
    let mut weighted_saturation = 0.0;
    for (area, color) in coverage_palette_color_entries(palette_json, category)? {
        let Some([red, green, blue]) = color else {
            continue;
        };
        total_area += area;
        weighted_saturation += hsl_saturation_from_rgb(red, green, blue) * area;
    }
    if !total_area.is_finite() || total_area <= 0.0 || !weighted_saturation.is_finite() {
        return None;
    }
    let saturation = weighted_saturation / total_area;
    saturation.is_finite().then_some(saturation)
}

fn hsl_saturation_from_rgb(red: u8, green: u8, blue: u8) -> f64 {
    let red = f64::from(red) / 255.0;
    let green = f64::from(green) / 255.0;
    let blue = f64::from(blue) / 255.0;
    let maximum = red.max(green).max(blue);
    let minimum = red.min(green).min(blue);
    let difference = maximum - minimum;
    if difference <= 0.0 {
        return 0.0;
    }
    let lightness = (maximum + minimum) / 2.0;
    let denominator = 1.0 - (2.0 * lightness - 1.0).abs();
    if denominator <= 0.0 {
        return 0.0;
    }
    (difference / denominator).clamp(0.0, 1.0)
}

fn palette_candidates(palette: &serde_json::Value, key: &str) -> Vec<HuePaletteCandidate> {
    palette
        .get(key)
        .and_then(serde_json::Value::as_array)
        .map(|candidates| {
            candidates
                .iter()
                .take(16)
                .filter_map(|candidate| palette_candidate(candidate, None))
                .collect()
        })
        .unwrap_or_default()
}

fn palette_candidate(
    candidate: &serde_json::Value,
    fallback_area: Option<f64>,
) -> Option<HuePaletteCandidate> {
    let object = candidate.as_object()?;
    let rgb = object
        .get("color")
        .and_then(parse_rgb_value)
        .or_else(|| object.get("rgb").and_then(parse_rgb_value))?;
    let category = object.get("category").and_then(serde_json::Value::as_str)?;
    let is_neutral = category.eq_ignore_ascii_case("neutral");
    let (chroma, rgb_is_emphasis) = match parsed_fraction(object.get("chroma")) {
        Some(chroma) => (
            chroma,
            !is_neutral
                && chroma >= crate::imaging::MIN_ACCENT_CHROMA
                && crate::imaging::is_emphasis_color_rgb(rgb[0], rgb[1], rgb[2]),
        ),
        None => {
            let (chroma, is_emphasis) =
                crate::imaging::oklab_chroma_and_emphasis_for_rgb(rgb[0], rgb[1], rgb[2]);
            (chroma, !is_neutral && is_emphasis)
        }
    };
    let is_chromatic =
        !is_neutral && chroma >= crate::imaging::MIN_ACCENT_CHROMA && rgb_is_emphasis;
    Some(HuePaletteCandidate {
        rgb,
        is_chromatic,
        rank: object
            .get("rank")
            .and_then(serde_json::Value::as_u64)
            .and_then(|rank| u8::try_from(rank).ok())
            .filter(|rank| (1..=5).contains(rank)),
        area_coverage: parsed_fraction(object.get("areaCoverage")).or(fallback_area)?,
        saliency_coverage: parsed_fraction(object.get("saliencyCoverage")),
        local_contrast: parsed_fraction(object.get("localContrast")),
        chroma,
        spatial_coherence: parsed_fraction(object.get("spatialCoherence")),
    })
}

fn parsed_fraction(value: Option<&serde_json::Value>) -> Option<f64> {
    value
        .and_then(serde_json::Value::as_f64)
        .filter(|value| value.is_finite() && *value >= 0.0)
        .map(|value| value.clamp(0.0, 1.0))
}

fn parse_rgb_value(value: &serde_json::Value) -> Option<[u8; 3]> {
    if let Some(color) = value.as_str() {
        return parse_hex_rgb(color);
    }
    if let Some(values) = value.as_array()
        && values.len() == 3
    {
        return Some([
            parse_rgb_channel(&values[0])?,
            parse_rgb_channel(&values[1])?,
            parse_rgb_channel(&values[2])?,
        ]);
    }
    let object = value.as_object()?;
    Some([
        parse_rgb_channel(object.get("r")?)?,
        parse_rgb_channel(object.get("g")?)?,
        parse_rgb_channel(object.get("b")?)?,
    ])
}

fn parse_rgb_channel(value: &serde_json::Value) -> Option<u8> {
    let channel = value.as_u64()?;
    u8::try_from(channel).ok()
}

fn parse_hex_rgb(color: &str) -> Option<[u8; 3]> {
    let hex = color.strip_prefix('#').unwrap_or(color);
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some([
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ])
}

fn deduplicate_palette_candidates(
    candidates: Vec<HuePaletteCandidate>,
) -> Vec<HuePaletteCandidate> {
    let mut deduplicated = Vec::<HuePaletteCandidate>::with_capacity(candidates.len());
    for candidate in candidates {
        if let Some(existing) = deduplicated
            .iter_mut()
            .find(|existing| existing.rgb == candidate.rgb)
        {
            existing.area_coverage = existing.area_coverage.max(candidate.area_coverage);
            existing.is_chromatic &= candidate.is_chromatic;
            existing.rank = min_optional_rank(existing.rank, candidate.rank);
            existing.saliency_coverage =
                max_optional_fraction(existing.saliency_coverage, candidate.saliency_coverage);
            existing.local_contrast =
                max_optional_fraction(existing.local_contrast, candidate.local_contrast);
            existing.chroma = existing.chroma.max(candidate.chroma);
            existing.spatial_coherence =
                max_optional_fraction(existing.spatial_coherence, candidate.spatial_coherence);
        } else {
            deduplicated.push(candidate);
        }
    }
    deduplicated
}

fn max_optional_fraction(left: Option<f64>, right: Option<f64>) -> Option<f64> {
    match (left, right) {
        (Some(left), Some(right)) => Some(left.max(right)),
        (Some(value), None) | (None, Some(value)) => Some(value),
        (None, None) => None,
    }
}

fn min_optional_rank(left: Option<u8>, right: Option<u8>) -> Option<u8> {
    match (left, right) {
        (Some(left), Some(right)) => Some(left.min(right)),
        (Some(value), None) | (None, Some(value)) => Some(value),
        (None, None) => None,
    }
}

fn color_hue(rgb: [u8; 3]) -> Option<f64> {
    let [red, green, blue] = rgb.map(f64::from);
    let maximum = red.max(green).max(blue);
    let minimum = red.min(green).min(blue);
    let delta = maximum - minimum;
    if maximum <= 0.0 || delta <= f64::EPSILON {
        return None;
    }
    let hue = if (maximum - red).abs() <= f64::EPSILON {
        60.0 * ((green - blue) / delta).rem_euclid(6.0)
    } else if (maximum - green).abs() <= f64::EPSILON {
        60.0 * ((blue - red) / delta + 2.0)
    } else {
        60.0 * ((red - green) / delta + 4.0)
    };
    Some(hue.rem_euclid(360.0))
}

#[allow(clippy::too_many_arguments)]
fn legacy_color_hue_match(
    hue_histogram_json: Option<&str>,
    dominant_color_rgb: Option<&str>,
    dominant_color_coverage: Option<f64>,
    dominant_color_category: Option<&str>,
    center: f64,
    allowed_distance: f64,
    area_threshold: f64,
    strictness: f64,
) -> bool {
    let Some(rgb) = dominant_color_rgb.and_then(parse_hex_rgb) else {
        return false;
    };
    let dominant_is_chromatic =
        dominant_color_category.is_some_and(|category| !category.eq_ignore_ascii_case("neutral"));
    let main_color_matches = dominant_is_chromatic
        && color_hue(rgb).is_some_and(|hue| circular_distance(center, hue) <= allowed_distance);
    let legacy_coverage = dominant_color_coverage
        .filter(|coverage| coverage.is_finite() && *coverage >= 0.0)
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    let histogram_area = legacy_hue_histogram_area(
        hue_histogram_json,
        center,
        allowed_distance,
        legacy_coverage,
    );
    let estimated_area = if histogram_area > 0.0 {
        histogram_area
    } else if hue_histogram_json.is_none() && main_color_matches {
        legacy_coverage * LEGACY_DOMINANT_COLOR_AREA_FACTOR
    } else {
        0.0
    };
    let main_color_required = strictness >= STRICT_COLOR_HUE_MAIN_THRESHOLD;
    (!main_color_required || main_color_matches)
        && estimated_area >= area_threshold
        && estimated_area > 0.0
}

fn legacy_hue_histogram_area(
    histogram_json: Option<&str>,
    center: f64,
    allowed_distance: f64,
    legacy_coverage: f64,
) -> f64 {
    let Some(histogram_json) = histogram_json.filter(|json| json.len() <= 1024) else {
        return 0.0;
    };
    let Ok(histogram) = serde_json::from_str::<Vec<f64>>(histogram_json) else {
        return 0.0;
    };
    if histogram.len() != 12 {
        return 0.0;
    }
    let total = histogram
        .iter()
        .copied()
        .filter(|value| value.is_finite() && *value > 0.0)
        .sum::<f64>();
    if total <= 0.0 {
        return 0.0;
    }
    let matched = histogram
        .iter()
        .enumerate()
        .filter(|(bin, _)| {
            let bin_center = *bin as f64 * 30.0 + 15.0;
            circular_distance(center, bin_center) + 15.0 <= allowed_distance
        })
        .map(|(_, value)| {
            if value.is_finite() {
                value.max(0.0)
            } else {
                0.0
            }
        })
        .sum::<f64>();
    (legacy_coverage * (matched / total)).clamp(0.0, 1.0)
}

fn sql_literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn active_semantic_model_sql(column: &str, fallback: &str) -> String {
    format!(
        "COALESCE((SELECT {column} FROM semantic_models WHERE is_active=1 ORDER BY id DESC LIMIT 1), {})",
        sql_literal(fallback)
    )
}

fn default_semantic_model_metadata() -> ModelMetadata {
    crate::semantic::default_topic_model_metadata()
}

fn sha256_file(path: &Path) -> AppResult<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let bytes = file.read(&mut buffer)?;
        if bytes == 0 {
            break;
        }
        hasher.update(&buffer[..bytes]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn add_string_in_filter(
    clauses: &mut Vec<String>,
    values: &mut Vec<Value>,
    column: &str,
    selected: &[String],
) {
    if !selected.is_empty() {
        clauses.push(format!("{column} IN ({})", placeholders(selected.len())));
        values.extend(selected.iter().cloned().map(Value::Text));
    }
}

fn add_number_bound(
    clauses: &mut Vec<String>,
    values: &mut Vec<Value>,
    column: &str,
    operator: &str,
    value: Option<f64>,
) {
    if let Some(value) = value.filter(|value| value.is_finite()) {
        clauses.push(format!("{column}{operator}?"));
        values.push(Value::Real(value));
    }
}

fn placeholders(count: usize) -> String {
    std::iter::repeat_n("?", count)
        .collect::<Vec<_>>()
        .join(",")
}

fn escape_like(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn semantic_labels_for_asset(
    connection: &Connection,
    asset_id: i64,
) -> AppResult<Vec<SemanticLabelResult>> {
    let profile_compatible = active_siglip2_profile_compatible_sql();
    let (active_model_name, active_model_version, active_analysis_version) =
        active_topic_model_identity_sql();
    let current_result = topic_result_exists_sql_for_asset_current("a");
    let legacy_result = topic_result_exists_sql_for_asset_legacy("a");
    let subject_model_name = sql_literal(SUBJECT_MODEL_NAME);
    let subject_model_version = sql_literal(SUBJECT_MODEL_VERSION);
    let subject_version_compatibility = subject_version_compatibility_sql("subject_labels");
    let mut statement = connection.prepare(&format!(
        "SELECT sl.label, sl.display_name, sl.similarity, sl.threshold, sl.model_name,
                sl.model_version, sl.analysis_version, sl.category_group, sl.taxonomy_version,
                sl.generated_at, sl.is_manual, sl.is_primary
         FROM (
             SELECT label, display_name, similarity, threshold, model_name, model_version,
                    analysis_version, category_group, taxonomy_version, generated_at,
                    is_manual, is_primary, asset_id, source_fingerprint
             FROM semantic_labels
             WHERE asset_id=?1 AND model_name={model_name}
               AND model_version={model_version}
               AND analysis_version IN ({analysis_current}, {analysis_v6})
               AND ((analysis_version={analysis_current} AND taxonomy_version={taxonomy_v7})
                    OR (analysis_version={analysis_v6} AND taxonomy_version={taxonomy_v6}))
             UNION ALL
             SELECT label, display_name, similarity, threshold, model_name, model_version,
                    analysis_version, 'subject' AS category_group, taxonomy_version,
                    generated_at, 0 AS is_manual, 0 AS is_primary, asset_id, source_fingerprint
             FROM subject_labels
             WHERE asset_id=?1 AND model_name={subject_model_name}
               AND model_version={subject_model_version}
               AND {subject_version_compatibility}
         ) sl
         JOIN assets a ON a.id=sl.asset_id AND sl.source_fingerprint=a.fingerprint
         WHERE sl.category_group='subject'
            OR ({profile_compatible}
                AND (sl.analysis_version={analysis_current}
                     OR (sl.analysis_version={analysis_v6} AND a.semantic_status='completed'
                         AND {legacy_result} AND NOT {current_result})))
         ORDER BY sl.is_primary DESC, sl.similarity DESC, sl.label ASC",
        model_name = active_model_name,
        model_version = active_model_version,
        analysis_current = active_analysis_version,
        analysis_v6 = sql_literal(SIGLIP2_LEGACY_ANALYSIS_VERSION_V6),
        taxonomy_v7 = sql_literal(TAXONOMY_VERSION),
        taxonomy_v6 = sql_literal(SIGLIP2_LEGACY_TAXONOMY_VERSION_V6),
        profile_compatible = profile_compatible,
        legacy_result = legacy_result,
        current_result = current_result,
    ))?;
    let rows = statement.query_map(params![asset_id], |row| {
        let stored_label_id: String = row.get(0)?;
        let category_group: String = row.get(7)?;
        let is_primary = row.get::<_, i64>(11)? != 0;
        let Some(label_id) =
            canonical_stored_label_id(&stored_label_id, &category_group, is_primary)
        else {
            return Ok(None);
        };
        let label_id = label_id.to_owned();
        let stored_display_name: String = row.get(1)?;
        Ok(Some(SemanticLabelResult {
            display_name: known_display_name_for_label_id(&label_id)
                .unwrap_or(stored_display_name.as_str())
                .to_owned(),
            label_id,
            category_group,
            similarity: row.get(2)?,
            threshold: row.get(3)?,
            model_name: row.get(4)?,
            model_version: row.get(5)?,
            analysis_version: row.get(6)?,
            taxonomy_version: row.get(8)?,
            analyzed_at: row.get(9)?,
            is_manual: row.get::<_, i64>(10)? != 0,
            is_primary,
        }))
    })?;
    rows.filter_map(|row| match row {
        Ok(Some(label)) => Some(Ok(label)),
        Ok(None) => None,
        Err(error) => Some(Err(error)),
    })
    .collect::<Result<Vec<_>, _>>()
    .map_err(AppError::from)
}

fn semantic_labels_for_assets(
    connection: &Connection,
    asset_ids: &[i64],
) -> AppResult<HashMap<i64, Vec<SemanticLabelResult>>> {
    if asset_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let profile_compatible = active_siglip2_profile_compatible_sql();
    let (active_model_name, active_model_version, active_analysis_version) =
        active_topic_model_identity_sql();
    let current_result = topic_result_exists_sql_for_asset_current("a");
    let legacy_result = topic_result_exists_sql_for_asset_legacy("a");
    let subject_model_name = sql_literal(SUBJECT_MODEL_NAME);
    let subject_model_version = sql_literal(SUBJECT_MODEL_VERSION);
    let subject_version_compatibility = subject_version_compatibility_sql("subject_labels");
    let ids = placeholders(asset_ids.len());
    let sql = format!(
        "SELECT sl.asset_id, sl.label, sl.display_name, sl.similarity, sl.threshold,
                sl.model_name, sl.model_version, sl.analysis_version, sl.category_group,
                sl.taxonomy_version, sl.generated_at, sl.is_manual, sl.is_primary
         FROM (
             SELECT asset_id, label, display_name, similarity, threshold, model_name,
                    model_version, analysis_version, category_group, taxonomy_version,
                    generated_at, is_manual, is_primary, source_fingerprint
             FROM semantic_labels
             WHERE asset_id IN ({ids}) AND model_name={model_name}
               AND model_version={model_version}
               AND analysis_version IN ({analysis_current}, {analysis_v6})
               AND ((analysis_version={analysis_current} AND taxonomy_version={taxonomy_v7})
                    OR (analysis_version={analysis_v6} AND taxonomy_version={taxonomy_v6}))
             UNION ALL
             SELECT asset_id, label, display_name, similarity, threshold, model_name,
                    model_version, analysis_version, 'subject' AS category_group,
                    taxonomy_version, generated_at, 0 AS is_manual, 0 AS is_primary,
                    source_fingerprint
             FROM subject_labels
             WHERE asset_id IN ({ids}) AND model_name={subject_model_name}
               AND model_version={subject_model_version}
               AND {subject_version_compatibility}
         ) sl
         JOIN assets a ON a.id=sl.asset_id AND sl.source_fingerprint=a.fingerprint
         WHERE sl.category_group='subject'
            OR ({profile_compatible}
                AND (sl.analysis_version={analysis_current}
                     OR (sl.analysis_version={analysis_v6} AND a.semantic_status='completed'
                         AND {legacy_result} AND NOT {current_result})))
         ORDER BY sl.asset_id, sl.is_primary DESC, sl.similarity DESC, sl.label ASC",
        ids = ids,
        model_name = active_model_name,
        model_version = active_model_version,
        analysis_current = active_analysis_version,
        analysis_v6 = sql_literal(SIGLIP2_LEGACY_ANALYSIS_VERSION_V6),
        taxonomy_v7 = sql_literal(TAXONOMY_VERSION),
        taxonomy_v6 = sql_literal(SIGLIP2_LEGACY_TAXONOMY_VERSION_V6),
        profile_compatible = profile_compatible,
        legacy_result = legacy_result,
        current_result = current_result,
        subject_model_name = subject_model_name,
        subject_model_version = subject_model_version,
        subject_version_compatibility = subject_version_compatibility,
    );
    let mut query_values = Vec::with_capacity(asset_ids.len() * 2);
    query_values.extend(asset_ids.iter().copied().map(Value::Integer));
    query_values.extend(asset_ids.iter().copied().map(Value::Integer));
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map(params_from_iter(query_values.iter()), |row| {
        let asset_id: i64 = row.get(0)?;
        let stored_label_id: String = row.get(1)?;
        let category_group: String = row.get(8)?;
        let is_primary = row.get::<_, i64>(12)? != 0;
        let Some(label_id) =
            canonical_stored_label_id(&stored_label_id, &category_group, is_primary)
        else {
            return Ok(None);
        };
        let label_id = label_id.to_owned();
        let stored_display_name: String = row.get(2)?;
        Ok(Some((
            asset_id,
            SemanticLabelResult {
                display_name: known_display_name_for_label_id(&label_id)
                    .unwrap_or(stored_display_name.as_str())
                    .to_owned(),
                label_id,
                category_group,
                similarity: row.get(3)?,
                threshold: row.get(4)?,
                model_name: row.get(5)?,
                model_version: row.get(6)?,
                analysis_version: row.get(7)?,
                taxonomy_version: row.get(9)?,
                analyzed_at: row.get(10)?,
                is_manual: row.get::<_, i64>(11)? != 0,
                is_primary,
            },
        )))
    })?;
    let mut result = HashMap::<i64, Vec<SemanticLabelResult>>::new();
    for row in rows {
        let Some((asset_id, label)) = row? else {
            continue;
        };
        result.entry(asset_id).or_default().push(label);
    }
    Ok(result)
}

fn manual_classifications_for_assets(
    connection: &Connection,
    asset_ids: &[i64],
) -> AppResult<HashMap<i64, ManualClassification>> {
    if asset_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let ids = placeholders(asset_ids.len());
    let mut result = HashMap::<i64, ManualClassification>::new();
    let mut values = asset_ids
        .iter()
        .copied()
        .map(Value::Integer)
        .collect::<Vec<_>>();
    let mut statement = connection.prepare(&format!(
        "SELECT asset_id, field, value_json
         FROM manual_classification_overrides
         WHERE asset_id IN ({ids})
         ORDER BY asset_id, field",
        ids = ids,
    ))?;
    let rows = statement.query_map(params_from_iter(values.iter()), |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    for row in rows {
        let (asset_id, field, value_json) = row?;
        let value: serde_json::Value = serde_json::from_str(&value_json)?;
        let manual = result.entry(asset_id).or_default();
        match field.as_str() {
            FIELD_PRIMARY_CATEGORY => {
                manual.primary_category = value
                    .as_str()
                    .map(|value| canonical_topic_id(value).unwrap_or(value).to_owned())
            }
            FIELD_TONE => manual.tone = value.as_str().map(str::to_owned),
            FIELD_SATURATION_LEVEL => manual.saturation_level = value.as_str().map(str::to_owned),
            FIELD_DOMINANT_COLOR_CATEGORY => {
                manual.dominant_color_categories = Some(
                    value
                        .as_array()
                        .ok_or_else(|| {
                            AppError::InvalidArgument(
                                "stored dominant color override is not an array".to_owned(),
                            )
                        })?
                        .iter()
                        .filter_map(|value| value.as_str().map(str::to_owned))
                        .collect(),
                )
            }
            _ => {}
        }
    }

    values = asset_ids.iter().copied().map(Value::Integer).collect();
    let mut statement = connection.prepare(&format!(
        "SELECT asset_id, tag_id, state
         FROM manual_tag_overrides
         WHERE asset_id IN ({ids})
         ORDER BY asset_id, tag_id",
        ids = ids,
    ))?;
    let rows = statement.query_map(params_from_iter(values.iter()), |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    for row in rows {
        let (asset_id, tag_id, state) = row?;
        let manual = result.entry(asset_id).or_default();
        let tag_id = canonical_subject_id(&tag_id).unwrap_or(&tag_id).to_owned();
        match state.as_str() {
            "add" => manual.auxiliary_tag_additions.push(tag_id),
            "remove" => manual.auxiliary_tag_removals.push(tag_id),
            _ => {}
        }
    }
    Ok(result)
}

fn classification_revisions_for_assets(
    connection: &Connection,
    asset_ids: &[i64],
) -> AppResult<HashMap<i64, i64>> {
    if asset_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let ids = placeholders(asset_ids.len());
    let values = asset_ids
        .iter()
        .copied()
        .map(Value::Integer)
        .collect::<Vec<_>>();
    let mut statement = connection.prepare(&format!(
        "SELECT id, classification_revision FROM assets WHERE id IN ({ids})",
        ids = ids,
    ))?;
    let rows = statement.query_map(params_from_iter(values.iter()), |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
    })?;
    rows.collect::<Result<HashMap<_, _>, _>>()
        .map_err(AppError::from)
}

fn delete_subject_identity(transaction: &Transaction<'_>, asset_id: i64) -> AppResult<()> {
    transaction.execute(
        "DELETE FROM subject_labels
         WHERE asset_id=?1 AND model_name=?2 AND model_version=?3
           AND analysis_version=?4 AND taxonomy_version=?5",
        params![
            asset_id,
            SUBJECT_MODEL_NAME,
            SUBJECT_MODEL_VERSION,
            SUBJECT_ANALYSIS_VERSION,
            SUBJECT_TAXONOMY_VERSION,
        ],
    )?;
    transaction.execute(
        "DELETE FROM subject_analysis_runs
         WHERE asset_id=?1 AND model_name=?2 AND model_version=?3
           AND analysis_version=?4 AND taxonomy_version=?5",
        params![
            asset_id,
            SUBJECT_MODEL_NAME,
            SUBJECT_MODEL_VERSION,
            SUBJECT_ANALYSIS_VERSION,
            SUBJECT_TAXONOMY_VERSION,
        ],
    )?;
    Ok(())
}

fn delete_legacy_subject_identity(transaction: &Transaction<'_>, asset_id: i64) -> AppResult<()> {
    // Legacy rows are matched by their version pair alone: pre-migration
    // databases stored them under the old detector identity, while tests and
    // in-place upgrades may still carry the current identity with the old
    // version pair.
    for table in ["subject_labels", "subject_analysis_runs"] {
        transaction.execute(
            &format!(
                "DELETE FROM {table}
                 WHERE asset_id=?1 AND analysis_version=?2 AND taxonomy_version=?3"
            ),
            params![
                asset_id,
                SUBJECT_LEGACY_ANALYSIS_VERSION,
                SUBJECT_LEGACY_TAXONOMY_VERSION,
            ],
        )?;
    }
    Ok(())
}

/// Removes subject rows produced by any other detector generation, so a
/// re-analysis never leaves stale labels behind for the same asset.
fn delete_superseded_subject_identity(
    transaction: &Transaction<'_>,
    asset_id: i64,
) -> AppResult<()> {
    for table in ["subject_labels", "subject_analysis_runs"] {
        transaction.execute(
            &format!(
                "DELETE FROM {table}
                 WHERE asset_id=?1 AND (model_name<>?2 OR model_version<>?3
                       OR analysis_version<>?4 OR taxonomy_version<>?5)"
            ),
            params![
                asset_id,
                SUBJECT_MODEL_NAME,
                SUBJECT_MODEL_VERSION,
                SUBJECT_ANALYSIS_VERSION,
                SUBJECT_TAXONOMY_VERSION,
            ],
        )?;
    }
    Ok(())
}

fn effective_classification_for_asset(
    connection: &Connection,
    asset: &AssetListItem,
) -> AppResult<EffectiveClassification> {
    let revision: i64 = connection.query_row(
        "SELECT classification_revision FROM assets WHERE id=?1",
        [asset.id],
        |row| row.get(0),
    )?;
    let semantic_labels = semantic_labels_for_asset(connection, asset.id)?;
    let manual = manual_classification_for_asset(connection, asset.id)?;
    let auto_primary = auto_primary_category_for_asset(connection, asset.id)?;
    Ok(resolve_effective_classification(
        asset,
        revision,
        &semantic_labels,
        manual,
        auto_primary,
    ))
}

/// The asset fields effective classification depends on. Keeping them in a small
/// struct lets bulk callers load only these columns instead of building a full
/// `AssetListItem` for every asset.
struct ClassificationAssetInputs {
    tone_label: Option<String>,
    saturation_label: Option<String>,
    color_palette: Option<ColorPalette>,
    dominant_color_category: Option<String>,
}

impl ClassificationAssetInputs {
    fn from_asset(asset: &AssetListItem) -> Self {
        Self {
            tone_label: asset.tone_label.clone(),
            saturation_label: asset.saturation_label.clone(),
            color_palette: asset.color_palette.clone(),
            dominant_color_category: asset.dominant_color_category.clone(),
        }
    }
}

fn classification_inputs_for_assets(
    connection: &Connection,
    asset_ids: &[i64],
) -> AppResult<HashMap<i64, ClassificationAssetInputs>> {
    let mut result = HashMap::with_capacity(asset_ids.len());
    for batch in asset_ids.chunks(SQLITE_IN_QUERY_BATCH_SIZE) {
        let ids = placeholders(batch.len());
        let values = batch
            .iter()
            .copied()
            .map(Value::Integer)
            .collect::<Vec<_>>();
        let mut statement = connection.prepare(&format!(
            "SELECT a.id, tf.tone_label, cf.saturation_label, cf.dominant_colors_json,
                    cf.dominant_color_category
             FROM assets a
             LEFT JOIN tone_features tf ON tf.asset_id=a.id
             LEFT JOIN color_features cf ON cf.asset_id=a.id
             WHERE a.id IN ({ids})",
            ids = ids,
        ))?;
        let rows = statement.query_map(params_from_iter(values.iter()), |row| {
            Ok((
                row.get::<_, i64>(0)?,
                ClassificationAssetInputs {
                    tone_label: row.get(1)?,
                    saturation_label: row.get(2)?,
                    color_palette: parse_color_palette(row.get(3)?),
                    dominant_color_category: row.get(4)?,
                },
            ))
        })?;
        for row in rows {
            let (asset_id, inputs) = row?;
            result.insert(asset_id, inputs);
        }
    }
    Ok(result)
}

fn resolve_effective_classification(
    asset: &AssetListItem,
    revision: i64,
    semantic_labels: &[SemanticLabelResult],
    manual: ManualClassification,
    projected_auto_primary_category: Option<String>,
) -> EffectiveClassification {
    resolve_effective_classification_from(
        &ClassificationAssetInputs::from_asset(asset),
        revision,
        semantic_labels,
        manual,
        projected_auto_primary_category,
    )
}

fn resolve_effective_classification_from(
    inputs: &ClassificationAssetInputs,
    revision: i64,
    semantic_labels: &[SemanticLabelResult],
    manual: ManualClassification,
    projected_auto_primary_category: Option<String>,
) -> EffectiveClassification {
    let auto = AutoClassification {
        primary_category: projected_auto_primary_category,
        auxiliary_tags: semantic_labels
            .iter()
            .filter(|label| label.category_group == "subject" && !label.is_primary)
            .map(|label| {
                canonical_subject_id(&label.label_id)
                    .unwrap_or(&label.label_id)
                    .to_owned()
            })
            .collect::<Vec<_>>(),
        tone: inputs.tone_label.clone(),
        dominant_color_categories: dominant_color_categories(
            inputs.color_palette.as_ref(),
            inputs.dominant_color_category.as_deref(),
        ),
        saturation_level: inputs.saturation_label.clone(),
    };
    let mut classification = resolve_classification(revision, auto, manual);
    classification.primary_category.effective = classification
        .primary_category
        .manual
        .as_deref()
        .map(project_primary_category_id)
        .or_else(|| classification.primary_category.auto.clone());
    classification
}

fn project_primary_category_id(label_id: &str) -> String {
    if crate::topics::is_active_topic_id(label_id) || label_id == "photo_other" {
        label_id.to_owned()
    } else {
        "photo_other".to_owned()
    }
}

fn auto_primary_category_for_asset(
    connection: &Connection,
    asset_id: i64,
) -> AppResult<Option<String>> {
    let expression = auto_primary_category_expression();
    connection
        .query_row(
            &format!("SELECT {expression} FROM assets a WHERE a.id=?1"),
            [asset_id],
            |row| row.get(0),
        )
        .optional()
        .map(|value| value.flatten())
        .map_err(AppError::from)
}

fn auto_primary_categories_for_assets(
    connection: &Connection,
    asset_ids: &[i64],
) -> AppResult<HashMap<i64, Option<String>>> {
    let mut result = HashMap::with_capacity(asset_ids.len());
    let compatible_profile = active_siglip2_profile_compatible_sql();
    let expression = auto_primary_category_expression_with_profile(
        "(SELECT profile_ok FROM active_semantic_profile)",
    );
    for batch in asset_ids.chunks(SQLITE_IN_QUERY_BATCH_SIZE) {
        let ids = placeholders(batch.len());
        let mut statement = connection.prepare(&format!(
            "WITH active_semantic_profile AS (SELECT {compatible_profile} AS profile_ok)
             SELECT a.id, {expression} FROM assets a WHERE a.id IN ({ids})"
        ))?;
        let rows = statement.query_map(params_from_iter(batch.iter()), |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?))
        })?;
        result.extend(rows.collect::<Result<Vec<_>, _>>()?);
    }
    Ok(result)
}

fn manual_classification_for_asset(
    connection: &Connection,
    asset_id: i64,
) -> AppResult<ManualClassification> {
    let mut manual = ManualClassification::default();
    let mut statement = connection.prepare(
        "SELECT field, value_json
         FROM manual_classification_overrides
         WHERE asset_id=?1
         ORDER BY field",
    )?;
    let rows = statement.query_map([asset_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (field, value_json) = row?;
        let value: serde_json::Value = serde_json::from_str(&value_json)?;
        match field.as_str() {
            FIELD_PRIMARY_CATEGORY => {
                manual.primary_category = value
                    .as_str()
                    .map(|value| canonical_topic_id(value).unwrap_or(value).to_owned())
            }
            FIELD_TONE => manual.tone = value.as_str().map(str::to_owned),
            FIELD_SATURATION_LEVEL => manual.saturation_level = value.as_str().map(str::to_owned),
            FIELD_DOMINANT_COLOR_CATEGORY => {
                manual.dominant_color_categories = Some(
                    value
                        .as_array()
                        .ok_or_else(|| {
                            AppError::InvalidArgument(
                                "stored dominant color override is not an array".to_owned(),
                            )
                        })?
                        .iter()
                        .filter_map(|value| value.as_str().map(str::to_owned))
                        .collect(),
                )
            }
            _ => {}
        }
    }

    let mut statement = connection.prepare(
        "SELECT tag_id, state
         FROM manual_tag_overrides
         WHERE asset_id=?1
         ORDER BY tag_id",
    )?;
    let rows = statement.query_map([asset_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (tag_id, state) = row?;
        let tag_id = canonical_subject_id(&tag_id).unwrap_or(&tag_id).to_owned();
        match state.as_str() {
            "add" => manual.auxiliary_tag_additions.push(tag_id),
            "remove" => manual.auxiliary_tag_removals.push(tag_id),
            _ => {}
        }
    }
    Ok(manual)
}

fn apply_effective_fields(asset: &mut AssetListItem) {
    if let Some(candidate) = asset.color_palette.as_ref().and_then(main_color_candidate) {
        asset.dominant_color = Some(candidate.color.clone());
        asset.dominant_color_category = Some(candidate.category.clone());
    }
    asset.tone_label = asset.classification.tone.effective.clone();
    asset.saturation_label = asset.classification.saturation_level.effective.clone();
    asset.dominant_color_category = asset
        .classification
        .dominant_color_categories
        .effective
        .as_ref()
        .and_then(|values| values.first().cloned());
}

fn dominant_color_categories(
    color_palette: Option<&ColorPalette>,
    dominant_color_category: Option<&str>,
) -> Vec<String> {
    let mut categories = Vec::new();
    if let Some(palette) = color_palette {
        let meaningful = palette
            .coverage_palette
            .iter()
            .filter(|candidate| candidate.area_coverage >= crate::imaging::MIN_MAIN_COLOR_AREA)
            .take(2)
            .collect::<Vec<_>>();
        let candidates = if meaningful.is_empty() {
            palette.coverage_palette.first().into_iter().collect()
        } else {
            meaningful
        };
        for candidate in candidates {
            if !categories.iter().any(|value| value == &candidate.category) {
                categories.push(candidate.category.clone());
            }
        }
    }
    if categories.is_empty()
        && let Some(category) = dominant_color_category
    {
        categories.push(category.to_owned());
    }
    categories
}

fn main_color_candidate(palette: &ColorPalette) -> Option<&crate::models::ColorCandidate> {
    palette
        .coverage_palette
        .iter()
        .find(|candidate| candidate.area_coverage >= crate::imaging::MIN_MAIN_COLOR_AREA)
        .or_else(|| palette.coverage_palette.first())
        .or_else(|| palette.prominent_palette.first())
}

fn parse_color_palette(value: Option<String>) -> Option<ColorPalette> {
    value.and_then(|value| serde_json::from_str::<ColorPalette>(&value).ok())
}

fn semantic_progress_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SemanticProgress> {
    Ok(SemanticProgress {
        job_id: row.get(0)?,
        library_id: row.get(1)?,
        status: row.get(2)?,
        total: row.get::<_, i64>(3)?.max(0) as u64,
        processed: row.get::<_, i64>(4)?.max(0) as u64,
        completed: row.get::<_, i64>(5)?.max(0) as u64,
        failed: row.get::<_, i64>(6)?.max(0) as u64,
        skipped: row.get::<_, i64>(7)?.max(0) as u64,
        current_asset_id: None,
        current_path: None,
        execution_backend: row.get(8)?,
        model_name: row.get(9)?,
        model_version: row.get(10)?,
        error: row.get(11)?,
        ..SemanticProgress::default()
    })
}

fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn reject_source_root_overlapping_active_output(
    connection: &Connection,
    source_root: &Path,
) -> AppResult<()> {
    let source_key = identity_key(source_root);
    let mut statement = connection.prepare(
        "SELECT target_root_path FROM copy_export_jobs
         WHERE state IN ('queued','running','cancelling','rolling_back')",
    )?;
    let roots = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(statement);
    for output_root in roots {
        let output_key = identity_key(Path::new(&output_root));
        if is_same_or_descendant(&source_key, &output_key)
            || is_same_or_descendant(&output_key, &source_key)
        {
            return Err(AppError::InvalidArgument(
                "a source root cannot overlap an active copy export target".into(),
            ));
        }
    }
    Ok(())
}

fn copy_plan_status_sql(status: &CopyPlanStatus) -> &'static str {
    match status {
        CopyPlanStatus::Ready => "ready",
        CopyPlanStatus::Blocked => "blocked",
        CopyPlanStatus::Stale => "stale",
        CopyPlanStatus::Consumed => "consumed",
    }
}

fn copy_plan_status_from_sql(value: &str) -> AppResult<CopyPlanStatus> {
    match value {
        "ready" => Ok(CopyPlanStatus::Ready),
        "blocked" => Ok(CopyPlanStatus::Blocked),
        "stale" => Ok(CopyPlanStatus::Stale),
        "consumed" => Ok(CopyPlanStatus::Consumed),
        other => Err(AppError::InvalidArgument(format!(
            "unknown copy export plan status: {other}"
        ))),
    }
}

fn copy_item_status_sql(status: &CopyPlanItemStatus) -> &'static str {
    match status {
        CopyPlanItemStatus::Ready => "ready",
        CopyPlanItemStatus::Blocked => "blocked",
        CopyPlanItemStatus::Skipped => "skipped",
    }
}

fn merge_duplicate_assets(
    transaction: &Transaction<'_>,
    duplicates: &HashMap<String, Vec<i64>>,
) -> AppResult<()> {
    for ids in duplicates.values().filter(|ids| ids.len() > 1) {
        let survivor = select_duplicate_survivor(
            transaction,
            "assets",
            ids,
            "CASE WHEN file_status='present' THEN 0 ELSE 1 END,
             CASE WHEN scan_status='indexed' THEN 0 ELSE 1 END,
             CASE WHEN analysis_status='completed' THEN 0 ELSE 1 END,
             COALESCE(last_seen_at, '') DESC,
             last_seen_scan DESC,
             id DESC",
        )?;
        for duplicate in ids.iter().copied().filter(|id| *id != survivor) {
            transaction.execute(
                "UPDATE assets
                 SET rating=MAX(rating, (SELECT rating FROM assets WHERE id=?2)),
                     color_label=COALESCE(color_label,
                                         (SELECT color_label FROM assets WHERE id=?2)),
                     is_favorite=MAX(is_favorite,
                                     (SELECT is_favorite FROM assets WHERE id=?2)),
                     classification_revision=MAX(
                         classification_revision,
                         (SELECT classification_revision FROM assets WHERE id=?2)
                     )
                 WHERE id=?1",
                params![survivor, duplicate],
            )?;
            merge_asset_library_assignment(transaction, survivor, duplicate)?;
            merge_manual_classification_overrides(transaction, survivor, duplicate)?;
            merge_manual_tag_overrides(transaction, survivor, duplicate)?;
            transaction.execute(
                "INSERT OR IGNORE INTO collection_assets(collection_id, asset_id, added_at)
                 SELECT collection_id, ?1, added_at
                 FROM collection_assets WHERE asset_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "UPDATE edit_export_plans SET asset_id=?1 WHERE asset_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "UPDATE face_detections SET asset_id=?1 WHERE asset_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "INSERT OR IGNORE INTO thumbnails(
                    asset_id, cache_path, spec, source_modified_at, source_size,
                    status, error_message, updated_at
                 )
                 SELECT ?1, cache_path, spec, source_modified_at, source_size,
                        status, error_message, updated_at
                 FROM thumbnails WHERE asset_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "INSERT OR IGNORE INTO tone_features(
                    asset_id, brightness_mean, brightness_median, brightness_low_percentile,
                    brightness_high_percentile, shadow_ratio, highlight_ratio, contrast,
                    dynamic_range, tone_label, exposure_label, contrast_label,
                    algorithm_version, analyzed_at
                 )
                 SELECT ?1, brightness_mean, brightness_median, brightness_low_percentile,
                        brightness_high_percentile, shadow_ratio, highlight_ratio, contrast,
                        dynamic_range, tone_label, exposure_label, contrast_label,
                        algorithm_version, analyzed_at
                 FROM tone_features WHERE asset_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "INSERT OR IGNORE INTO color_features(
                    asset_id, saturation_mean, saturation_median, chroma_mean,
                    dominant_color_rgb, dominant_color_category, dominant_colors_json,
                    hue_histogram_json, warmth_score, neutral_ratio, colorfulness,
                    monochrome_probability, dominant_color_coverage, saturation_label,
                    algorithm_version, analyzed_at
                 )
                 SELECT ?1, saturation_mean, saturation_median, chroma_mean,
                        dominant_color_rgb, dominant_color_category, dominant_colors_json,
                        hue_histogram_json, warmth_score, neutral_ratio, colorfulness,
                        monochrome_probability, dominant_color_coverage, saturation_label,
                        algorithm_version, analyzed_at
                 FROM color_features WHERE asset_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "INSERT OR IGNORE INTO semantic_labels(
                    asset_id, label, similarity, model_name, model_version,
                    analysis_version, generated_at, is_manual, is_excluded,
                    display_name, threshold, source_fingerprint, is_primary,
                    category_group, taxonomy_version
                 )
                 SELECT ?1, label, similarity, model_name, model_version,
                        analysis_version, generated_at, is_manual, is_excluded,
                        display_name, threshold, source_fingerprint, is_primary,
                        category_group, taxonomy_version
                 FROM semantic_labels WHERE asset_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "INSERT OR IGNORE INTO semantic_embeddings(
                    asset_id, model_name, model_version, analysis_version,
                    source_fingerprint, taxonomy_version, dimensions, vector_blob, generated_at
                 )
                 SELECT ?1, model_name, model_version, analysis_version,
                        source_fingerprint, taxonomy_version, dimensions, vector_blob, generated_at
                 FROM semantic_embeddings WHERE asset_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "INSERT OR IGNORE INTO subject_analysis_runs(
                    asset_id, source_fingerprint, model_name, model_version,
                    analysis_version, taxonomy_version, status, error_message, analyzed_at
                 )
                 SELECT ?1, (SELECT fingerprint FROM assets WHERE id=?1), model_name,
                        model_version, analysis_version, taxonomy_version, status,
                        error_message, analyzed_at
                 FROM subject_analysis_runs WHERE asset_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "INSERT OR IGNORE INTO subject_labels(
                    asset_id, label, display_name, similarity, threshold, model_name,
                    model_version, analysis_version, taxonomy_version, source_fingerprint,
                    generated_at
                 )
                 SELECT ?1, label, display_name, similarity, threshold, model_name,
                        model_version, analysis_version, taxonomy_version,
                        (SELECT fingerprint FROM assets WHERE id=?1), generated_at
                 FROM subject_labels WHERE asset_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "INSERT OR IGNORE INTO analysis_job_items(
                    job_id, asset_id, source_fingerprint, status, attempts,
                    error_message, updated_at
                 )
                 SELECT job_id, ?1, source_fingerprint, status, attempts,
                        error_message, updated_at
                 FROM analysis_job_items WHERE asset_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "DELETE FROM analysis_job_items WHERE asset_id=?1",
                [duplicate],
            )?;

            let organization_items = {
                let mut statement = transaction.prepare(
                    "SELECT id, plan_id
                     FROM organization_plan_items
                     WHERE asset_id=?1",
                )?;
                statement
                    .query_map([duplicate], |row| {
                        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
                    })?
                    .collect::<Result<Vec<_>, _>>()?
            };
            for (duplicate_item_id, plan_id) in organization_items {
                let survivor_item_id: Option<i64> = transaction
                    .query_row(
                        "SELECT id FROM organization_plan_items
                         WHERE plan_id=?1 AND asset_id=?2",
                        params![plan_id, survivor],
                        |row| row.get(0),
                    )
                    .optional()?;
                if let Some(survivor_item_id) = survivor_item_id {
                    transaction.execute(
                        "UPDATE organization_plan_issues SET item_id=?1 WHERE item_id=?2",
                        params![survivor_item_id, duplicate_item_id],
                    )?;
                    transaction.execute(
                        "DELETE FROM organization_plan_items WHERE id=?1",
                        [duplicate_item_id],
                    )?;
                } else {
                    transaction.execute(
                        "UPDATE organization_plan_items SET asset_id=?1 WHERE id=?2",
                        params![survivor, duplicate_item_id],
                    )?;
                }
            }

            transaction.execute("DELETE FROM assets WHERE id=?1", [duplicate])?;
        }
    }
    Ok(())
}

fn merge_duplicate_libraries(
    transaction: &Transaction<'_>,
    duplicates: &HashMap<String, Vec<i64>>,
) -> AppResult<()> {
    for ids in duplicates.values().filter(|ids| ids.len() > 1) {
        let survivor = select_duplicate_survivor(
            transaction,
            "libraries",
            ids,
            "CASE status
                 WHEN 'ready' THEN 0
                 WHEN 'scanning' THEN 1
                 ELSE 2
             END,
             COALESCE(last_scan_at, '') DESC,
             scan_generation DESC,
             id DESC",
        )?;
        for duplicate in ids.iter().copied().filter(|id| *id != survivor) {
            merge_library_assignments(transaction, survivor, duplicate)?;
            transaction.execute(
                "UPDATE assets SET library_id=?1 WHERE library_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "UPDATE analysis_jobs SET library_id=?1 WHERE library_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "UPDATE file_operation_jobs SET library_id=?1 WHERE library_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "UPDATE organization_plans SET library_id=?1 WHERE library_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute(
                "UPDATE saved_views SET library_id=?1 WHERE library_id=?2",
                params![survivor, duplicate],
            )?;
            let duplicate_parent: Option<i64> = transaction
                .query_row(
                    "SELECT parent_library_id FROM libraries WHERE id=?1",
                    [duplicate],
                    |row| row.get::<_, Option<i64>>(0),
                )
                .optional()?
                .flatten();
            let survivor_parent: Option<i64> = transaction
                .query_row(
                    "SELECT parent_library_id FROM libraries WHERE id=?1",
                    [survivor],
                    |row| row.get::<_, Option<i64>>(0),
                )
                .optional()?
                .flatten();
            if survivor_parent.is_none()
                && duplicate_parent.is_some_and(|parent| parent != survivor && parent != duplicate)
            {
                transaction.execute(
                    "UPDATE libraries SET parent_library_id=?2 WHERE id=?1",
                    params![survivor, duplicate_parent],
                )?;
            }
            let duplicate_parent_relation: String = transaction.query_row(
                "SELECT parent_relation FROM libraries WHERE id=?1",
                [duplicate],
                |row| row.get(0),
            )?;
            if duplicate_parent_relation == "manual" {
                transaction.execute(
                    "UPDATE libraries SET parent_relation='manual' WHERE id=?1",
                    [survivor],
                )?;
            }
            transaction.execute(
                "UPDATE libraries SET parent_library_id=?1 WHERE parent_library_id=?2",
                params![survivor, duplicate],
            )?;
            transaction.execute("DELETE FROM libraries WHERE id=?1", [duplicate])?;
        }
    }
    Ok(())
}

fn select_duplicate_survivor(
    transaction: &Transaction<'_>,
    table: &str,
    ids: &[i64],
    order_by: &str,
) -> AppResult<i64> {
    let sql = format!(
        "SELECT id FROM {table} WHERE id IN ({}) ORDER BY {order_by} LIMIT 1",
        placeholders(ids.len())
    );
    transaction
        .query_row(&sql, params_from_iter(ids.iter()), |row| row.get(0))
        .map_err(AppError::from)
}

fn merge_asset_library_assignment(
    transaction: &Transaction<'_>,
    survivor: i64,
    duplicate: i64,
) -> AppResult<()> {
    let duplicate_assignment: Option<(i64, String)> = transaction
        .query_row(
            "SELECT library_id, assigned_at
             FROM asset_library_assignments WHERE asset_id=?1",
            [duplicate],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((library_id, assigned_at)) = duplicate_assignment else {
        return Ok(());
    };

    let survivor_assigned_at: Option<String> = transaction
        .query_row(
            "SELECT assigned_at FROM asset_library_assignments WHERE asset_id=?1",
            [survivor],
            |row| row.get(0),
        )
        .optional()?;
    match survivor_assigned_at {
        None => {
            transaction.execute(
                "INSERT INTO asset_library_assignments(asset_id, library_id, assigned_at)
                 VALUES(?1, ?2, ?3)",
                params![survivor, library_id, assigned_at],
            )?;
        }
        Some(current) if assigned_at > current => {
            transaction.execute(
                "UPDATE asset_library_assignments
                 SET library_id=?2, assigned_at=?3 WHERE asset_id=?1",
                params![survivor, library_id, assigned_at],
            )?;
        }
        Some(_) => {}
    }
    Ok(())
}

fn merge_manual_classification_overrides(
    transaction: &Transaction<'_>,
    survivor: i64,
    duplicate: i64,
) -> AppResult<()> {
    let rows = {
        let mut statement = transaction.prepare(
            "SELECT field, value_json, updated_at
             FROM manual_classification_overrides WHERE asset_id=?1",
        )?;
        statement
            .query_map([duplicate], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
    };
    for (field, value_json, updated_at) in rows {
        let current: Option<String> = transaction
            .query_row(
                "SELECT updated_at FROM manual_classification_overrides
                 WHERE asset_id=?1 AND field=?2",
                params![survivor, field],
                |row| row.get(0),
            )
            .optional()?;
        match current {
            None => {
                transaction.execute(
                    "INSERT INTO manual_classification_overrides(
                        asset_id, field, value_json, updated_at
                     ) VALUES(?1, ?2, ?3, ?4)",
                    params![survivor, field, value_json, updated_at],
                )?;
            }
            Some(current) if updated_at > current => {
                transaction.execute(
                    "UPDATE manual_classification_overrides
                     SET value_json=?3, updated_at=?4
                     WHERE asset_id=?1 AND field=?2",
                    params![survivor, field, value_json, updated_at],
                )?;
            }
            Some(_) => {}
        }
    }
    Ok(())
}

fn merge_manual_tag_overrides(
    transaction: &Transaction<'_>,
    survivor: i64,
    duplicate: i64,
) -> AppResult<()> {
    let rows = {
        let mut statement = transaction.prepare(
            "SELECT tag_id, state, updated_at
             FROM manual_tag_overrides WHERE asset_id=?1",
        )?;
        statement
            .query_map([duplicate], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
    };
    for (tag_id, state, updated_at) in rows {
        let current: Option<String> = transaction
            .query_row(
                "SELECT updated_at FROM manual_tag_overrides
                 WHERE asset_id=?1 AND tag_id=?2",
                params![survivor, tag_id],
                |row| row.get(0),
            )
            .optional()?;
        match current {
            None => {
                transaction.execute(
                    "INSERT INTO manual_tag_overrides(asset_id, tag_id, state, updated_at)
                     VALUES(?1, ?2, ?3, ?4)",
                    params![survivor, tag_id, state, updated_at],
                )?;
            }
            Some(current) if updated_at > current => {
                transaction.execute(
                    "UPDATE manual_tag_overrides
                     SET state=?3, updated_at=?4
                     WHERE asset_id=?1 AND tag_id=?2",
                    params![survivor, tag_id, state, updated_at],
                )?;
            }
            Some(_) => {}
        }
    }
    Ok(())
}

fn merge_library_assignments(
    transaction: &Transaction<'_>,
    survivor: i64,
    duplicate: i64,
) -> AppResult<()> {
    let rows = {
        let mut statement = transaction.prepare(
            "SELECT asset_id, assigned_at
             FROM asset_library_assignments WHERE library_id=?1",
        )?;
        statement
            .query_map([duplicate], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?
    };
    for (asset_id, assigned_at) in rows {
        let current: Option<(i64, String)> = transaction
            .query_row(
                "SELECT library_id, assigned_at
                 FROM asset_library_assignments WHERE asset_id=?1",
                [asset_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        match current {
            None => {
                transaction.execute(
                    "INSERT INTO asset_library_assignments(asset_id, library_id, assigned_at)
                     VALUES(?1, ?2, ?3)",
                    params![asset_id, survivor, assigned_at],
                )?;
            }
            Some((current_library, current))
                if current_library == duplicate || assigned_at > current =>
            {
                transaction.execute(
                    "UPDATE asset_library_assignments
                     SET library_id=?2, assigned_at=?3 WHERE asset_id=?1",
                    params![asset_id, survivor, assigned_at],
                )?;
            }
            Some(_) => {}
        }
    }
    transaction.execute(
        "DELETE FROM asset_library_assignments WHERE library_id=?1",
        [duplicate],
    )?;
    Ok(())
}

fn as_i64(value: u64) -> i64 {
    value.min(i64::MAX as u64) as i64
}

fn library_name(source_path: &Path, fallback: &str) -> String {
    source_path
        .file_name()
        .or_else(|| Path::new(fallback).file_name())
        .map(|value| value.to_string_lossy().into_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "图库".into())
}

fn path_depth(value: &str) -> usize {
    value
        .split('/')
        .filter(|component| !component.is_empty())
        .count()
}

fn migrate_unified_source_collection(transaction: &Transaction<'_>) -> AppResult<()> {
    normalize_source_hierarchy_for_migration(transaction)?;

    let default_collection_id = ensure_default_collection(transaction)?;
    let timestamp = now();
    transaction.execute(
        "INSERT OR IGNORE INTO collection_assets(collection_id, asset_id, added_at)
         SELECT ?1, id, ?2 FROM assets WHERE is_favorite=1",
        params![default_collection_id, timestamp],
    )?;
    transaction.execute(
        "UPDATE assets
         SET is_favorite=CASE WHEN EXISTS(
             SELECT 1 FROM collection_assets ca
             WHERE ca.collection_id=?1 AND ca.asset_id=assets.id
         ) THEN 1 ELSE 0 END",
        [default_collection_id],
    )?;

    migrate_legacy_asset_library_assignments(transaction)?;
    Ok(())
}

fn normalize_source_hierarchy_for_migration(transaction: &Transaction<'_>) -> AppResult<()> {
    let rows = {
        let mut statement = transaction.prepare(
            "SELECT id, root_path, source_path
             FROM libraries ORDER BY id",
        )?;
        statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
    };

    let mut libraries = Vec::with_capacity(rows.len());
    for (library_id, root_path, source_path) in rows {
        let source_path = if source_path.trim().is_empty() {
            root_path
        } else {
            source_path
        };
        let source_identity_key = if source_path.trim().is_empty() {
            String::new()
        } else {
            identity_key(Path::new(&source_path))
        };
        transaction.execute(
            "UPDATE libraries
             SET source_path=?2, source_identity_key=?3,
                 parent_library_id=NULL, parent_relation='source'
             WHERE id=?1",
            params![library_id, source_path, source_identity_key],
        )?;
        if !source_identity_key.is_empty() {
            libraries.push((library_id, source_identity_key));
        }
    }

    for (library_id, source_identity_key) in &libraries {
        let parent_library_id = libraries
            .iter()
            .filter(|(candidate_id, candidate_key)| {
                candidate_id != library_id
                    && is_same_or_descendant(candidate_key, source_identity_key)
            })
            .max_by_key(|(candidate_id, candidate_key)| (path_depth(candidate_key), -*candidate_id))
            .map(|(candidate_id, _)| *candidate_id);
        transaction.execute(
            "UPDATE libraries SET parent_library_id=?2, parent_relation='source'
             WHERE id=?1",
            params![library_id, parent_library_id],
        )?;
    }
    Ok(())
}

fn root_collection_name_exists(transaction: &Transaction<'_>, name: &str) -> AppResult<bool> {
    Ok(transaction.query_row(
        "SELECT EXISTS(
             SELECT 1 FROM collections
             WHERE parent_collection_id IS NULL AND name=?1 COLLATE NOCASE
         )",
        [name],
        |row| row.get(0),
    )?)
}

fn available_root_collection_name(
    transaction: &Transaction<'_>,
    base_name: &str,
    conflict_suffix: &str,
) -> AppResult<String> {
    let base_name = if base_name.trim().is_empty() {
        "收藏夹"
    } else {
        base_name.trim()
    };
    for attempt in 0..10_000_i64 {
        let candidate = match attempt {
            0 => base_name.to_owned(),
            1 => format!("{base_name}{conflict_suffix}"),
            value => format!("{base_name}{conflict_suffix} {value}"),
        };
        if !root_collection_name_exists(transaction, &candidate)? {
            return Ok(candidate);
        }
    }
    Err(AppError::InvalidArgument(format!(
        "unable to allocate a unique collection name for {base_name}"
    )))
}

fn ensure_default_collection(transaction: &Transaction<'_>) -> AppResult<i64> {
    if let Some(collection_id) = transaction
        .query_row(
            "SELECT id FROM collections WHERE system_key='default_favorites'",
            [],
            |row| row.get(0),
        )
        .optional()?
    {
        return Ok(collection_id);
    }

    let name = available_root_collection_name(transaction, "默认收藏", "（系统）")?;
    let timestamp = now();
    transaction.execute(
        "INSERT INTO collections(
             name, description, created_at, updated_at,
             parent_collection_id, collection_kind, system_key, display_order
         ) VALUES(?1, '', ?2, ?2, NULL, 'system_favorites',
                  'default_favorites', -1)",
        params![name, timestamp],
    )?;
    Ok(transaction.last_insert_rowid())
}

fn migrate_legacy_asset_library_assignments(transaction: &Transaction<'_>) -> AppResult<()> {
    let assignments = {
        let mut statement = transaction.prepare(
            "SELECT assignment.asset_id, assignment.library_id, assignment.assigned_at,
                    library.name, library.source_path, library.root_path
             FROM asset_library_assignments assignment
             LEFT JOIN libraries library ON library.id=assignment.library_id
             ORDER BY assignment.library_id, assignment.asset_id",
        )?;
        statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
    };

    let mut collection_by_library = HashMap::<i64, i64>::new();
    for (asset_id, library_id, assigned_at, library_name, source_path, root_path) in assignments {
        let Some(library_name) = library_name
            .or(source_path)
            .or(root_path)
            .filter(|value| !value.trim().is_empty())
        else {
            return Err(AppError::InvalidArgument(format!(
                "legacy asset assignment {asset_id} points to missing library {library_id}"
            )));
        };
        let collection_id = if let Some(collection_id) = collection_by_library.get(&library_id) {
            *collection_id
        } else {
            let name = available_root_collection_name(transaction, &library_name, "（迁移）")?;
            let timestamp = now();
            transaction.execute(
                "INSERT INTO collections(
                     name, description, created_at, updated_at,
                     parent_collection_id, collection_kind, system_key, display_order
                 ) VALUES(?1, '由旧图库归属迁移', ?2, ?2, NULL, 'manual', NULL,
                          COALESCE((SELECT MAX(display_order)+1 FROM collections), 0))",
                params![name, timestamp],
            )?;
            let collection_id = transaction.last_insert_rowid();
            collection_by_library.insert(library_id, collection_id);
            collection_id
        };
        let added_at = if assigned_at.trim().is_empty() {
            now()
        } else {
            assigned_at
        };
        transaction.execute(
            "INSERT OR IGNORE INTO collection_assets(collection_id, asset_id, added_at)
             VALUES(?1, ?2, ?3)",
            params![collection_id, asset_id, added_at],
        )?;
    }
    Ok(())
}

fn relative_path_for_owner(owner_source_path: &Path, absolute_path: &Path) -> String {
    if let Ok(relative) = absolute_path.strip_prefix(owner_source_path) {
        return relative.to_string_lossy().into_owned();
    }

    let owner_key = identity_key(owner_source_path);
    let asset_key = identity_key(absolute_path);
    if is_same_or_descendant(&owner_key, &asset_key) {
        let owner_component_count = owner_source_path.components().count();
        let mut relative = PathBuf::new();
        for component in absolute_path.components().skip(owner_component_count) {
            relative.push(component.as_os_str());
        }
        return relative.to_string_lossy().into_owned();
    }

    absolute_path.to_string_lossy().into_owned()
}

fn rebuild_library_hierarchy(transaction: &Transaction<'_>) -> AppResult<()> {
    let libraries = {
        let mut statement = transaction.prepare(
            "SELECT id, source_identity_key
             FROM libraries
             WHERE source_identity_key <> ''
             ORDER BY id",
        )?;
        statement
            .query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?
    };

    let source_library_ids = {
        let mut statement = transaction.prepare(
            "SELECT id FROM libraries
             WHERE source_identity_key <> '' AND parent_relation='source'
             ORDER BY id",
        )?;
        statement
            .query_map([], |row| row.get::<_, i64>(0))?
            .collect::<Result<Vec<_>, _>>()?
    };

    for library_id in source_library_ids {
        let Some((_, source_identity_key)) = libraries
            .iter()
            .find(|(candidate_id, _)| *candidate_id == library_id)
        else {
            continue;
        };
        let parent_library_id = libraries
            .iter()
            .filter(|(candidate_id, candidate_key)| {
                *candidate_id != library_id
                    && is_same_or_descendant(candidate_key, source_identity_key)
            })
            .max_by_key(|(_, candidate_key)| path_depth(candidate_key))
            .map(|(candidate_id, _)| *candidate_id);
        transaction.execute(
            "UPDATE libraries SET parent_library_id=?2 WHERE id=?1",
            params![library_id, parent_library_id],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn lookup_opt_tempdir() -> tempfile::TempDir {
        let repository_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repository root");
        let temp_parent = repository_root
            .join("test-data")
            .join(".tmp")
            .join("import-lookup-opt-20260927-6c98d72a")
            .join("rust-tests")
            .join("db");
        std::fs::create_dir_all(&temp_parent).expect("create owned test-data directory");
        tempfile::Builder::new()
            .prefix("lookup-session-")
            .tempdir_in(temp_parent)
            .expect("create test-owned lookup directory")
    }

    fn insert_lookup_test_asset(
        repository: &Repository,
        library_id: i64,
        path: &Path,
        asset_identity_key: &str,
        file_size: i64,
        modified_at: i64,
    ) -> i64 {
        let connection = repository.open().expect("open fixture writer");
        let path_text = path.to_string_lossy().into_owned();
        let relative_path = path
            .file_name()
            .expect("fixture file name")
            .to_string_lossy()
            .into_owned();
        let file_name = relative_path.clone();
        let extension = path
            .extension()
            .expect("fixture extension")
            .to_string_lossy()
            .into_owned();
        let timestamp = now();
        connection
            .execute(
                "INSERT INTO assets(
                    library_id, asset_identity_key, absolute_path, relative_path,
                    file_name, extension, file_size, modified_at, fingerprint,
                    analysis_status, first_seen_at, last_seen_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'lookup-test',
                          'completed', ?9, ?9)",
                params![
                    library_id,
                    asset_identity_key,
                    path_text,
                    relative_path,
                    file_name,
                    extension,
                    file_size,
                    modified_at,
                    timestamp,
                ],
            )
            .expect("insert fixture asset");
        connection.last_insert_rowid()
    }

    #[test]
    fn existing_asset_lookup_session_matches_api_and_observes_unicode_path_writes() {
        let temp = lookup_opt_tempdir();
        let source = temp.path().join("旅行 photos Путешествие 😀");
        std::fs::create_dir_all(&source).expect("create Unicode fixture directory");
        let first_path = source.join("照片 01.jpg");
        std::fs::write(&first_path, b"first fixture bytes").expect("write source fixture");
        let second_path = source.join("новая photo 😀.png");
        std::fs::write(&second_path, b"second fixture bytes").expect("write source fixture");

        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize database");
        let source_text = source.to_string_lossy().into_owned();
        let (library_id, _) = repository
            .begin_scan(&source_text, "lookup-session-unicode")
            .expect("create fixture library");

        let first_key = identity_key(&first_path);
        let first_id =
            insert_lookup_test_asset(&repository, library_id, &first_path, &first_key, 19, 123);
        let mut session = repository
            .existing_asset_lookup_session()
            .expect("open lookup session");

        let api_result = repository
            .find_existing_asset(&first_key)
            .expect("lookup through existing API");
        let session_result = session
            .find_existing_asset(&first_key)
            .expect("lookup through reusable session");
        assert_eq!(session_result, api_result);
        assert_eq!(
            session_result.as_ref().map(|asset| asset.id),
            Some(first_id)
        );

        let second_key = identity_key(&second_path);
        assert!(
            session
                .find_existing_asset(&second_key)
                .expect("initial lookup before writer commit")
                .is_none()
        );
        let second_id =
            insert_lookup_test_asset(&repository, library_id, &second_path, &second_key, 20, 456);
        let inserted = session
            .find_existing_asset(&second_key)
            .expect("lookup after committed insert")
            .expect("newly committed asset is visible");
        assert_eq!(inserted.id, second_id);
        assert_eq!(inserted.file_size, 20);

        let writer = repository.open().expect("open fixture updater");
        writer
            .execute(
                "UPDATE assets SET file_size=29, modified_at=789 WHERE id=?1",
                [first_id],
            )
            .expect("commit fixture update");
        let updated = session
            .find_existing_asset(&first_key)
            .expect("lookup after committed update")
            .expect("updated asset remains visible");
        assert_eq!(updated.file_size, 29);
        assert_eq!(updated.modified_at, 789);
    }

    #[test]
    fn hue_match_threshold_scales_with_minimum_whole_image_area() {
        assert!((color_hue_match_threshold(None) - 0.18).abs() < 1e-9);
        assert!((color_hue_match_threshold(Some(0.0)) - 0.04).abs() < 1e-9);
        assert!((color_hue_match_threshold(Some(1.0)) - 0.32).abs() < 1e-9);
        assert!((color_hue_match_threshold(Some(2.0)) - 0.32).abs() < 1e-9);
    }

    #[test]
    fn extracted_small_color_block_matches_default_query_but_not_strict_query() {
        let mut image = RgbaImage::from_pixel(64, 64, Rgba([55, 107, 181, 255]));
        for y in 22..42 {
            for x in 22..42 {
                image.put_pixel(x, y, Rgba([232, 58, 47, 255]));
            }
        }
        let features = crate::imaging::analyze_rgba(&image);
        let palette: ColorPalette =
            serde_json::from_str(&features.dominant_colors_json).expect("generated palette");
        let red_accent = palette
            .prominent_palette
            .iter()
            .find(|candidate| candidate.category == "red")
            .expect("red accent in generated prominence palette");
        assert_eq!(red_accent.rank, 2);
        assert!((red_accent.area_coverage - 0.09765625).abs() < 1e-9);
        assert!(red_accent.saliency_coverage >= red_accent.area_coverage);
        assert!(red_accent.spatial_coherence >= MIN_PROMINENT_HUE_SPATIAL_COHERENCE);
        assert_eq!(features.dominant_color_category, "blue");

        let mut tiny_image = RgbaImage::from_pixel(64, 64, Rgba([55, 107, 181, 255]));
        for y in 29..36 {
            for x in 29..35 {
                tiny_image.put_pixel(x, y, Rgba([232, 58, 47, 255]));
            }
        }
        let tiny = crate::imaging::analyze_rgba(&tiny_image);
        assert!(!color_hue_palette_matches(
            Some(&tiny.dominant_colors_json),
            Some(&tiny.hue_histogram_json),
            Some(&tiny.dominant_color_rgb),
            Some(tiny.dominant_color_coverage),
            Some(&tiny.dominant_color_category),
            Some(0.0),
            Some(30.0),
            Some(0.5),
        ));

        let mut noise_image = RgbaImage::from_pixel(64, 64, Rgba([55, 107, 181, 255]));
        for y in (0..64).step_by(3) {
            for x in (0..64).step_by(3) {
                noise_image.put_pixel(x, y, Rgba([232, 58, 47, 255]));
            }
        }
        let noise = crate::imaging::analyze_rgba(&noise_image);
        let noise_palette: ColorPalette =
            serde_json::from_str(&noise.dominant_colors_json).expect("generated noise palette");
        let noise_red_area = noise_palette
            .coverage_palette
            .iter()
            .find(|candidate| candidate.category == "red")
            .expect("red noise remains in the area palette");
        assert!(noise_red_area.area_coverage >= 0.10);
        assert!(
            noise_palette
                .prominent_palette
                .iter()
                .filter(|candidate| candidate.category == "red")
                .all(|candidate| candidate.spatial_coherence < MIN_PROMINENT_HUE_SPATIAL_COHERENCE)
        );
        assert!(!color_hue_palette_matches(
            Some(&noise.dominant_colors_json),
            Some(&noise.hue_histogram_json),
            Some(&noise.dominant_color_rgb),
            Some(noise.dominant_color_coverage),
            Some(&noise.dominant_color_category),
            Some(0.0),
            Some(30.0),
            Some(0.5),
        ));

        let temp = tempfile::tempdir().expect("test-owned database directory");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, asset_id) = seed_classifiable_asset(&repository, "generated-red-accent");
        repository
            .open()
            .expect("open generated palette database")
            .execute(
                "UPDATE color_features
                 SET dominant_color_rgb=?1, dominant_color_category=?2,
                     dominant_colors_json=?3, hue_histogram_json=?4,
                     dominant_color_coverage=?5
                 WHERE asset_id=?6",
                params![
                    features.dominant_color_rgb,
                    features.dominant_color_category,
                    features.dominant_colors_json,
                    features.hue_histogram_json,
                    features.dominant_color_coverage,
                    asset_id,
                ],
            )
            .expect("store generated palette");

        let list_at_strictness = |strictness| {
            repository
                .list_assets(
                    library_id,
                    AssetSortField::FileName,
                    SortDirection::Asc,
                    1,
                    10,
                    &AssetFilter {
                        color_hue_center: Some(0.0),
                        color_hue_width: Some(30.0),
                        color_hue_strictness: Some(strictness),
                        ..AssetFilter::default()
                    },
                )
                .expect("query extracted color palette")
        };

        let balanced = list_at_strictness(0.5);
        assert_eq!(balanced.total, 1);
        assert_eq!(balanced.items.len(), 1);
        assert_eq!(balanced.items[0].id, asset_id);

        let strict = list_at_strictness(0.8);
        assert_eq!(strict.total, 0);
        assert!(strict.items.is_empty());
    }

    #[test]
    fn palette_hue_uses_continuous_rgb_to_separate_red_and_blue() {
        assert!(matches_palette(
            vec![hue_candidate("#E83A2F", 0.62)],
            vec![],
            0.0,
            15.0,
            1.0,
        ));
        assert!(!matches_palette(
            vec![hue_candidate("#376BB5", 0.62)],
            vec![],
            0.0,
            15.0,
            1.0,
        ));
    }

    #[test]
    fn close_hues_match_across_zero_while_distant_hues_do_not() {
        assert!(matches_palette(
            vec![hue_candidate("#F00020", 0.62)],
            vec![],
            0.0,
            15.0,
            1.0,
        ));
        assert!(matches_palette(
            vec![hue_candidate("#E83A2F", 0.62)],
            vec![],
            358.0,
            15.0,
            1.0,
        ));
        assert!(!matches_palette(
            vec![hue_candidate("#D47C22", 0.62)],
            vec![],
            358.0,
            15.0,
            1.0,
        ));
    }

    #[test]
    fn dominant_color_gate_starts_at_the_frontend_boundary() {
        let coverage = vec![
            hue_candidate("#376BB5", 0.54),
            hue_candidate("#E83A2F", 0.46),
        ];
        assert!(matches_palette(coverage.clone(), vec![], 0.0, 15.0, 0.75,));
        assert!(!matches_palette(coverage, vec![], 0.0, 15.0, 0.8,));
    }

    #[test]
    fn chromatic_main_override_uses_coverage_first_with_area_still_required() {
        let mut red_main = hue_candidate("#E83A2F", 0.48);
        red_main["category"] = serde_json::json!("red");
        let mut gray_silhouette = hue_candidate("#777777", 0.52);
        gray_silhouette["category"] = serde_json::json!("neutral");
        assert!(matches_palette(
            vec![red_main, gray_silhouette],
            vec![],
            0.0,
            15.0,
            1.0,
        ));
        assert!(!matches_palette(
            vec![
                hue_candidate("#E83A2F", 0.20),
                hue_candidate("#777777", 0.80)
            ],
            vec![],
            0.0,
            15.0,
            1.0,
        ));
    }

    #[test]
    fn low_chroma_blue_and_orange_candidates_do_not_match_as_white_balance_casts() {
        let mut blue = hue_candidate("#A0A4AA", 0.62);
        blue["category"] = serde_json::json!("blue");
        blue["chroma"] = serde_json::json!(0.009);
        assert!(!matches_palette(vec![blue], vec![], 216.0, 15.0, 0.0));
        let mut orange = hue_candidate("#AFAAA5", 0.62);
        orange["category"] = serde_json::json!("orange");
        orange["chroma"] = serde_json::json!(0.009);
        assert!(!matches_palette(vec![orange], vec![], 30.0, 15.0, 0.0));
    }

    #[test]
    fn softly_colored_blue_remains_matchable_below_vivid_color_chroma() {
        let mut soft_blue = hue_candidate("#8FB3D8", 0.62);
        soft_blue["chroma"] = serde_json::json!(0.066);
        soft_blue["category"] = serde_json::json!("blue");
        assert!(matches_palette(vec![soft_blue], vec![], 216.0, 15.0, 1.0));
    }

    #[test]
    fn skin_tone_gate_preserves_orange_leaf_and_brown_wood_hues() {
        for (hex, chroma) in [("#D77A22", 0.1485), ("#A86B3C", 0.1000)] {
            let mut warm_color = hue_candidate(hex, 0.62);
            warm_color["chroma"] = serde_json::json!(chroma);
            warm_color["category"] = serde_json::json!("orange");
            assert!(matches_palette(vec![warm_color], vec![], 28.0, 30.0, 1.0));
        }
    }

    #[test]
    fn visibly_small_high_contrast_color_matches_below_balanced_area_threshold() {
        assert!(matches_palette(
            vec![
                hue_candidate("#E83A2F", 0.12),
                hue_candidate("#777777", 0.88)
            ],
            vec![hue_candidate("#E83A2F", 0.12)],
            0.0,
            15.0,
            0.5,
        ));
    }

    #[test]
    fn neutral_dominant_with_small_red_accent_fails_high_strictness() {
        let mut neutral = hue_candidate("#777777", 0.90);
        neutral["category"] = serde_json::json!("neutral");
        assert!(!matches_palette(
            vec![neutral, hue_candidate("#E83A2F", 0.10)],
            vec![hue_candidate("#E83A2F", 0.10)],
            0.0,
            15.0,
            1.0,
        ));
    }

    #[test]
    fn multiple_area_colors_add_together_but_duplicate_candidates_do_not() {
        assert!(matches_palette(
            vec![
                hue_candidate("#E83A2F", 0.24),
                hue_candidate("#EF4A35", 0.22),
                hue_candidate("#376BB5", 0.54),
            ],
            vec![
                hue_candidate("#E83A2F", 0.24),
                hue_candidate("#EF4A35", 0.22),
            ],
            0.0,
            30.0,
            0.5,
        ));
        assert!(!matches_palette(
            vec![
                hue_candidate("#E83A2F", 0.30),
                hue_candidate("#E83A2F", 0.30),
            ],
            vec![hue_candidate("#E83A2F", 0.30)],
            0.0,
            15.0,
            1.0,
        ));

        let repeated_accents = vec![hue_candidate("#EF4A35", 0.01); 8];
        assert!(!matches_palette(
            vec![hue_candidate("#E83A2F", 0.05)],
            repeated_accents,
            0.0,
            15.0,
            0.5,
        ));
    }

    #[test]
    fn prominent_palette_uses_actual_area_and_saliency_or_contrast_evidence() {
        let blue_background = vec![hue_candidate("#376BB5", 0.90)];
        assert!(matches_palette(
            blue_background.clone(),
            vec![hue_candidate("#E83A2F", 0.10)],
            0.0,
            30.0,
            0.5,
        ));

        let mut low_salience = hue_candidate("#E83A2F", 0.10);
        low_salience["saliencyCoverage"] = serde_json::json!(0.05);
        low_salience["localContrast"] = serde_json::json!(0.04);
        assert!(!matches_palette(
            blue_background.clone(),
            vec![low_salience],
            0.0,
            30.0,
            0.5,
        ));

        let mut incoherent = hue_candidate("#E83A2F", 0.10);
        incoherent["spatialCoherence"] = serde_json::json!(0.3);
        assert!(!matches_palette(
            blue_background,
            vec![incoherent],
            0.0,
            30.0,
            0.5,
        ));
    }

    #[test]
    fn current_palette_requires_prominent_evidence_without_histogram_fallback() {
        let mut legacy_accent = hue_candidate("#E83A2F", 0.10);
        let legacy_accent_object = legacy_accent.as_object_mut().expect("candidate object");
        legacy_accent_object.remove("saliencyCoverage");
        legacy_accent_object.remove("localContrast");
        legacy_accent_object.remove("spatialCoherence");
        let mut missing_rank = hue_candidate("#E83A2F", 0.10);
        missing_rank
            .as_object_mut()
            .expect("candidate object")
            .remove("rank");
        let mut zero_rank = hue_candidate("#E83A2F", 0.10);
        zero_rank["rank"] = serde_json::json!(0);
        let mut out_of_range_rank = hue_candidate("#E83A2F", 0.10);
        out_of_range_rank["rank"] = serde_json::json!(3);

        for legacy_accent in [legacy_accent, missing_rank, zero_rank, out_of_range_rank] {
            let palette = serde_json::json!({
                "coveragePalette": [hue_candidate("#376BB5", 0.70)],
                "prominentPalette": [legacy_accent]
            })
            .to_string();
            assert!(!color_hue_palette_matches(
                Some(&palette),
                Some("[100,0,0,0,0,0,0,0,0,0,0,0]"),
                Some("#E83A2F"),
                Some(0.60),
                Some("red"),
                Some(0.0),
                Some(30.0),
                Some(0.5),
            ));
        }
    }

    #[test]
    fn legacy_arrays_and_missing_palettes_fall_back_conservatively() {
        let legacy_array = serde_json::json!([
            {"color":"#E83A2F", "category":"red", "areaCoverage":0.30},
            {"color":"#376BB5", "category":"blue", "areaCoverage":0.70}
        ])
        .to_string();
        assert!(color_hue_palette_matches(
            Some(&legacy_array),
            None,
            Some("#E83A2F"),
            Some(0.70),
            Some("red"),
            Some(0.0),
            Some(30.0),
            Some(0.5),
        ));
        let histogram = "[100,0,0,0,0,0,0,0,0,0,0,0]";
        assert!(color_hue_palette_matches(
            None,
            Some(histogram),
            Some("#E83A2F"),
            Some(0.60),
            Some("red"),
            Some(0.0),
            Some(90.0),
            Some(1.0),
        ));
        assert!(!color_hue_palette_matches(
            None,
            Some(histogram),
            Some("#E83A2F"),
            Some(0.60),
            Some("red"),
            Some(0.0),
            Some(15.0),
            Some(1.0),
        ));
        assert!(!color_hue_palette_matches(
            Some("not json"),
            None,
            None,
            None,
            None,
            Some(0.0),
            Some(15.0),
            Some(1.0),
        ));
    }

    fn hue_candidate(color: &str, area_coverage: f64) -> serde_json::Value {
        serde_json::json!({
            "color": color,
            "category": "color",
            "rank": 1,
            "areaCoverage": area_coverage,
            "saliencyCoverage": 0.6,
            "localContrast": 0.4,
            "chroma": 0.14,
            "spatialCoherence": 0.7
        })
    }

    fn matches_palette(
        coverage_palette: Vec<serde_json::Value>,
        prominent_palette: Vec<serde_json::Value>,
        center: f64,
        width: f64,
        strictness: f64,
    ) -> bool {
        let palette = serde_json::json!({
            "coveragePalette": coverage_palette,
            "prominentPalette": prominent_palette
        })
        .to_string();
        color_hue_palette_matches(
            Some(&palette),
            None,
            None,
            None,
            None,
            Some(center),
            Some(width),
            Some(strictness),
        )
    }

    #[test]
    fn pending_catalog_gate_blocks_reads_but_allows_initialization_work() {
        let temp = tempfile::tempdir().expect("temp dir");
        let readiness = CatalogReadiness::initializing();
        let repository = Repository::new_with_startup_readiness(
            temp.path().join("database.sqlite3"),
            readiness.clone(),
        );

        assert!(matches!(
            repository.list_libraries(),
            Err(AppError::CatalogInitializing)
        ));
        repository
            .initialize()
            .expect("initialization uses ungated connections for its nested work");
        assert!(matches!(
            repository.list_libraries(),
            Err(AppError::CatalogInitializing)
        ));

        readiness.mark_ready();
        assert!(repository.list_libraries().is_ok());
    }

    #[test]
    fn failed_catalog_gate_returns_initialization_error_to_waiters() {
        let temp = tempfile::tempdir().expect("temp dir");
        let readiness = CatalogReadiness::initializing();
        let repository = Repository::new_with_startup_readiness(
            temp.path().join("database.sqlite3"),
            readiness.clone(),
        );
        readiness.mark_failed("fixture migration failure".into());

        assert_eq!(
            readiness.wait_until_ready().expect_err("failed startup"),
            "catalog initialization failed: fixture migration failure"
        );
        assert!(matches!(
            repository.list_libraries(),
            Err(AppError::CatalogInitializationFailed(message))
                if message == "fixture migration failure"
        ));
    }

    #[test]
    fn initialization_and_migration_are_idempotent() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("first initialization");
        repository.initialize().expect("second initialization");
        assert_eq!(repository.migration_version().expect("version"), 19);
        let connection = repository.open().expect("connection");
        for table in [
            "organization_plans",
            "organization_plan_items",
            "organization_plan_issues",
            "asset_library_assignments",
            "manual_classification_overrides",
            "manual_tag_overrides",
            "semantic_evidence",
            "subject_analysis_runs",
            "subject_labels",
            "catalog_backup_records",
            "organization_plans_v2",
            "organization_plan_items_v2",
            "copy_export_jobs",
            "copy_export_job_items",
            "file_operation_log",
        ] {
            let exists: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |row| row.get(0),
                )
                .expect("table lookup");
            assert_eq!(exists, 1, "missing table {table}");
        }
        for column in ["rating", "color_label"] {
            let exists: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM pragma_table_info('assets') WHERE name=?1",
                    [column],
                    |row| row.get(0),
                )
                .expect("column lookup");
            assert_eq!(exists, 1, "missing asset column {column}");
        }
        let taxonomy_version_exists: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('semantic_embeddings')
                 WHERE name='taxonomy_version'",
                [],
                |row| row.get(0),
            )
            .expect("semantic embedding taxonomy column");
        assert_eq!(taxonomy_version_exists, 1);
    }

    fn initialize_legacy_schema_at_version_15(repository: &Repository) {
        let mut connection = repository.open().expect("legacy database");
        connection
            .execute_batch(
                "CREATE TABLE schema_migrations(
                     version INTEGER PRIMARY KEY,
                     applied_at TEXT NOT NULL
                 )",
            )
            .expect("schema migrations");
        let migrations = [
            (1_i64, INITIAL_MIGRATION),
            (2_i64, SEMANTIC_MIGRATION),
            (3_i64, ORGANIZATION_MIGRATION),
            (4_i64, LIBRARY_UX_MIGRATION),
            (5_i64, LIBRARY_SOURCE_MIGRATION),
            (6_i64, ASSET_IDENTITY_MIGRATION),
            (7_i64, MANUAL_LIBRARY_HIERARCHY_MIGRATION),
            (8_i64, ASSET_LIBRARY_ASSIGNMENT_MIGRATION),
            (9_i64, MANUAL_CLASSIFICATION_MIGRATION),
            (10_i64, MANUAL_ASSET_MARKS_MIGRATION),
            (11_i64, PHOTO_WORKFLOW_MVP_MIGRATION),
            (12_i64, SEMANTIC_TAXONOMY_MIGRATION),
            (13_i64, PLACES365_EVIDENCE_MIGRATION),
            (14_i64, SUBJECT_ANALYSIS_MIGRATION),
            (15_i64, IMPORT_SUBFOLDER_SCOPE_MIGRATION),
        ];
        for (version, sql) in migrations {
            let transaction = connection
                .transaction()
                .expect("legacy migration transaction");
            transaction
                .execute_batch(sql)
                .expect("legacy migration SQL");
            transaction
                .execute(
                    "INSERT INTO schema_migrations(version, applied_at)
                     VALUES(?1, ?2)",
                    params![version, now()],
                )
                .expect("legacy migration marker");
            transaction.commit().expect("legacy migration commit");
        }
    }

    #[test]
    fn legacy_catalog_upgrade_creates_a_verified_pre_migration_backup() {
        let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test-data");
        let temp = tempfile::tempdir_in(fixture_root).expect("test-data temporary directory");
        let database_path = temp.path().join("catalog.sqlite3");
        let repository = Repository::new(&database_path);
        initialize_legacy_schema_at_version_15(&repository);

        repository.initialize().expect("upgrade legacy catalog");
        let connection = repository.open().expect("open upgraded catalog");
        let (backup_path, purpose, schema_version, integrity, fk_violations, restore_check): (
            String,
            String,
            i64,
            String,
            i64,
            String,
        ) = connection
            .query_row(
                "SELECT backup_path, purpose, schema_version, integrity_check,
                        foreign_key_check_count, restore_check
                 FROM catalog_backup_records",
                [],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )
            .expect("recorded recovery gate snapshot");
        assert!(Path::new(&backup_path).is_file());
        assert_eq!(purpose, "pre_migration");
        assert_eq!(schema_version, 15);
        assert_eq!(integrity, "ok");
        assert_eq!(fk_violations, 0);
        assert_eq!(restore_check, "restored_and_verified");
        let backup_path_ref = Path::new(&backup_path);
        let backup_id = backup_path_ref
            .file_stem()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix("catalog-"))
            .expect("backup id in path");
        let manifest_path =
            backup_path_ref.with_file_name(format!("catalog-{backup_id}.manifest.json"));
        let manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&manifest_path).expect("backup manifest"))
                .expect("parse backup manifest");
        let restore_check_path = PathBuf::from(
            manifest["restoreCheckPath"]
                .as_str()
                .expect("restore check path in manifest"),
        );
        assert!(restore_check_path.is_file());
        assert_eq!(
            manifest["restoreCheckBlake3"].as_str(),
            manifest["backupBlake3"].as_str()
        );
        assert_eq!(
            blake3_file(&restore_check_path).expect("hash retained restore-check copy"),
            manifest["backupBlake3"].as_str().expect("backup hash")
        );
        assert_eq!(repository.migration_version().expect("schema version"), 19);
        assert_eq!(
            verify_catalog_snapshot(Path::new(&backup_path), 15)
                .unwrap()
                .2,
            15
        );
    }

    #[test]
    fn unified_source_collection_migration_preserves_ownership_and_memberships() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("legacy.sqlite3"));
        initialize_legacy_schema_at_version_15(&repository);

        let connection = repository.open().expect("legacy fixture connection");
        connection
            .execute(
                "INSERT INTO libraries(
                     root_path, created_at, name, source_path, source_identity_key,
                     parent_library_id, parent_relation
                 ) VALUES('C:\\Photos', ?1, 'Photos', 'C:\\Photos', 'legacy-parent', NULL, 'source')",
                [now()],
            )
            .expect("parent source");
        let parent_library_id = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO libraries(
                     root_path, created_at, name, source_path, source_identity_key,
                     parent_library_id, parent_relation
                 ) VALUES('C:\\Photos\\Travel', ?1, 'Travel', 'C:\\Photos\\Travel',
                          'legacy-child', ?2, 'manual')",
                params![now(), parent_library_id],
            )
            .expect("manual child source");
        let child_library_id = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO libraries(
                     root_path, created_at, name, source_path, source_identity_key,
                     parent_library_id, parent_relation
                 ) VALUES('D:\\Old Target', ?1, '精选', 'D:\\Old Target',
                          'legacy-target', NULL, 'source')",
                [now()],
            )
            .expect("assignment target source");
        let target_library_id = connection.last_insert_rowid();

        connection
            .execute(
                "INSERT INTO collections(name, description, created_at, updated_at)
                 VALUES('精选', 'legacy collection', ?1, ?1)",
                [now()],
            )
            .expect("legacy collection");
        let legacy_collection_id = connection.last_insert_rowid();

        for (asset_id, library_id, file_name, favorite) in [
            (1_i64, parent_library_id, "parent.jpg", 1_i64),
            (2_i64, child_library_id, "child.jpg", 0_i64),
        ] {
            let absolute_path = if asset_id == 1 {
                "C:\\Photos\\parent.jpg"
            } else {
                "C:\\Photos\\Travel\\child.jpg"
            };
            connection
                .execute(
                    "INSERT INTO assets(
                         id, library_id, absolute_path, relative_path, file_name, extension,
                         file_size, modified_at, fingerprint, file_status, scan_status,
                         analysis_status, first_seen_at, last_seen_at, last_seen_scan,
                         asset_identity_key, is_favorite
                     ) VALUES(?1, ?2, ?3, ?4, ?5, 'jpg', 10, 1, ?6, 'present',
                              'indexed', 'completed', ?7, ?7, 1, ?8, ?9)",
                    params![
                        asset_id,
                        library_id,
                        absolute_path,
                        file_name,
                        file_name,
                        format!("legacy-{asset_id}"),
                        now(),
                        format!("legacy-identity-{asset_id}"),
                        favorite,
                    ],
                )
                .expect("legacy asset");
        }
        connection
            .execute(
                "INSERT INTO collection_assets(collection_id, asset_id, added_at)
                 VALUES(?1, 1, ?2)",
                params![legacy_collection_id, now()],
            )
            .expect("legacy collection member");
        connection
            .execute(
                "INSERT INTO asset_library_assignments(asset_id, library_id, assigned_at)
                 VALUES(1, ?1, ?2)",
                params![target_library_id, now()],
            )
            .expect("legacy assignment");
        drop(connection);

        repository.initialize().expect("apply unified migration");

        let connection = repository.open().expect("migrated connection");
        let default_collection: (i64, String, String) = connection
            .query_row(
                "SELECT id, collection_kind, system_key
                 FROM collections WHERE system_key='default_favorites'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("default collection");
        assert_eq!(default_collection.1, "system_favorites");
        assert_eq!(default_collection.2, "default_favorites");
        assert_eq!(
            connection
                .query_row(
                    "SELECT COUNT(*) FROM collection_assets
                     WHERE collection_id=?1 AND asset_id=1",
                    [default_collection.0],
                    |row| row.get::<_, i64>(0),
                )
                .expect("default member"),
            1
        );
        assert_eq!(
            connection
                .query_row("SELECT is_favorite FROM assets WHERE id=1", [], |row| {
                    row.get::<_, i64>(0)
                })
                .expect("favorite mirror"),
            1
        );
        let migrated_collection: (i64, String) = connection
            .query_row(
                "SELECT id, name FROM collections
                 WHERE description='由旧图库归属迁移'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("assignment collection");
        assert_eq!(migrated_collection.1, "精选（迁移）");
        assert_eq!(
            connection
                .query_row(
                    "SELECT COUNT(*) FROM collection_assets
                     WHERE collection_id=?1 AND asset_id=1",
                    [migrated_collection.0],
                    |row| row.get::<_, i64>(0),
                )
                .expect("assignment member"),
            1
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT COUNT(*) FROM asset_library_assignments
                     WHERE asset_id=1 AND library_id=?1",
                    [target_library_id],
                    |row| row.get::<_, i64>(0),
                )
                .expect("legacy assignment retained"),
            1
        );
        let child_parent: (Option<i64>, String) = connection
            .query_row(
                "SELECT parent_library_id, parent_relation
                 FROM libraries WHERE id=?1",
                [child_library_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("source hierarchy");
        assert_eq!(child_parent, (Some(parent_library_id), "source".into()));
        drop(connection);

        let target_assets = repository
            .list_assets(
                target_library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter::default(),
            )
            .expect("target source query");
        assert_eq!(target_assets.total, 0);
        let source_assets = repository
            .list_assets(
                parent_library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter::default(),
            )
            .expect("source query");
        assert_eq!(source_assets.total, 2);

        repository.initialize().expect("repeat unified migration");
        let connection = repository.open().expect("reopened migrated connection");
        assert_eq!(
            connection
                .query_row(
                    "SELECT COUNT(*) FROM collections
                     WHERE system_key='default_favorites'",
                    [],
                    |row| row.get::<_, i64>(0),
                )
                .expect("one default collection"),
            1
        );
    }

    #[test]
    fn active_semantic_model_key_is_persisted_for_startup_restore() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let connection = repository.open().expect("open database");
        connection
            .execute(
                "INSERT INTO semantic_models(
                    name, version, analysis_version, license, source_url,
                    model_sha256, tokenizer_sha256, model_path, tokenizer_path,
                    execution_backend, installed_at, is_active
                 ) VALUES(?1, ?2, ?3, 'Apache-2.0', 'https://example.test/model',
                          'model-sha', 'tokenizer-sha', 'model.onnx', 'tokenizer.json',
                          'direct_ml', '2026-08-17T00:00:00Z', 1)",
                params![
                    SIGLIP2_MODEL_NAME,
                    SIGLIP2_MODEL_VERSION,
                    SIGLIP2_ANALYSIS_VERSION
                ],
            )
            .expect("insert active semantic model");
        drop(connection);

        assert_eq!(
            repository
                .active_semantic_model_key()
                .expect("read active semantic model"),
            Some((
                SIGLIP2_MODEL_NAME.into(),
                SIGLIP2_MODEL_VERSION.into(),
                SIGLIP2_ANALYSIS_VERSION.into(),
                "direct_ml".into()
            ))
        );
    }

    #[test]
    fn semantic_job_progress_persists_actual_execution_backend() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let connection = repository.open().expect("open database");
        connection
            .execute(
                "INSERT INTO analysis_jobs(id, job_type, status, progress_total, created_at, updated_at)
                 VALUES(?1, 'semantic_classification', 'queued', 3, ?2, ?2)",
                params!["gpu-job", now()],
            )
            .expect("insert semantic job");
        drop(connection);

        repository
            .update_semantic_job_progress(&SemanticProgress {
                job_id: "gpu-job".into(),
                library_id: 0,
                status: "running".into(),
                total: 3,
                processed: 1,
                completed: 1,
                failed: 0,
                skipped: 0,
                current_asset_id: None,
                current_path: None,
                execution_backend: Some("direct_ml".into()),
                model_name: "SigLIP 2 Base".into(),
                model_version: "test".into(),
                error: None,
                ..SemanticProgress::default()
            })
            .expect("update semantic progress");

        let backend: String = repository
            .open()
            .expect("reopen database")
            .query_row(
                "SELECT execution_backend FROM analysis_jobs WHERE id=?1",
                ["gpu-job"],
                |row| row.get(0),
            )
            .expect("read execution backend");
        assert_eq!(backend, "direct_ml");
    }

    #[test]
    fn semantic_jobs_only_schedule_current_thumbnail_cache() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, _) = repository
            .begin_scan("C:\\fixtures\\semantic-thumbnails", "semantic-thumbnails")
            .expect("begin scan");
        let source_path = "C:\\fixtures\\semantic-thumbnails\\source.jpg";
        let connection = repository.open().expect("open database");
        connection
            .execute(
                "INSERT INTO assets(
                    library_id, asset_identity_key, absolute_path, relative_path, file_name,
                    extension, file_size, modified_at, fingerprint, file_status, scan_status,
                    analysis_status, first_seen_at, last_seen_at
                 ) VALUES(?1, 'c:/fixtures/semantic-thumbnails/source.jpg', ?2,
                          'source.jpg', 'source.jpg', 'jpg', 42, 123, 'fingerprint',
                          'present', 'indexed', 'completed', '2026-08-10T00:00:00Z',
                          '2026-08-10T00:00:00Z')",
                params![library_id, source_path],
            )
            .expect("asset without thumbnail");
        let asset_id = connection.last_insert_rowid();

        let no_thumbnail = repository
            .create_semantic_job("semantic-without-thumbnail", library_id, false, None)
            .expect("create job without thumbnail");
        assert!(no_thumbnail.is_empty());
        connection
            .execute(
                "UPDATE analysis_jobs SET status='completed' WHERE id='semantic-without-thumbnail'",
                [],
            )
            .expect("complete empty job");

        let thumbnail_path = temp.path().join("grid-640-v1.jpg");
        std::fs::write(&thumbnail_path, b"thumbnail").expect("write thumbnail fixture");
        connection
            .execute(
                "INSERT INTO thumbnails(
                    asset_id, cache_path, spec, source_modified_at, source_size, status, updated_at
                 ) VALUES(?1, ?2, ?3, 123, 42, 'ready', '2026-08-10T00:00:00Z')",
                params![
                    asset_id,
                    thumbnail_path.to_string_lossy().into_owned(),
                    crate::imaging::THUMBNAIL_SPEC,
                ],
            )
            .expect("thumbnail row");

        let with_thumbnail = repository
            .create_semantic_job("semantic-with-thumbnail", library_id, false, None)
            .expect("create job with thumbnail");
        assert_eq!(with_thumbnail.len(), 1);
        assert_eq!(with_thumbnail[0].absolute_path, PathBuf::from(source_path));
        assert_eq!(with_thumbnail[0].analysis_path, thumbnail_path);

        connection
            .execute("UPDATE assets SET modified_at=124 WHERE id=?1", [asset_id])
            .expect("stale source metadata");
        drop(connection);
        let recovered = repository
            .pending_semantic_candidates("semantic-with-thumbnail")
            .expect("recover pending job");
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0].absolute_path, PathBuf::from(source_path));
        assert!(recovered[0].analysis_path.as_os_str().is_empty());
    }

    #[test]
    fn siglip2_v3_job_requeues_assets_with_only_v2_results() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, asset_id) = seed_classifiable_asset(&repository, "siglip2-v4-requeue");
        let legacy_analysis_version = "photo-organizer-semantic-topic-candidates-siglip2-v2";
        let thumbnail_path = temp.path().join("asset-grid-640-v1.jpg");
        std::fs::write(&thumbnail_path, b"thumbnail fixture").expect("write thumbnail fixture");

        let connection = repository.open().expect("open database");
        connection
            .execute(
                "UPDATE semantic_labels SET analysis_version=?1 WHERE asset_id=?2",
                params![legacy_analysis_version, asset_id],
            )
            .expect("downgrade seeded result to v2");
        connection
            .execute(
                "INSERT INTO thumbnails(
                    asset_id, cache_path, spec, source_modified_at, source_size, status, updated_at
                 ) SELECT ?1, ?2, ?3, modified_at, file_size, 'ready', ?4
                 FROM assets WHERE id=?1",
                params![
                    asset_id,
                    thumbnail_path.to_string_lossy().into_owned(),
                    crate::imaging::THUMBNAIL_SPEC,
                    now()
                ],
            )
            .expect("insert current thumbnail");
        drop(connection);

        let candidates = repository
            .create_semantic_job("siglip2-v4-requeue-job", library_id, false, None)
            .expect("create v3 job");

        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].id, asset_id);
        assert_eq!(candidates[0].analysis_version, SIGLIP2_ANALYSIS_VERSION);
        assert_eq!(candidates[0].model_name, SIGLIP2_MODEL_NAME);
        assert_eq!(candidates[0].model_version, SIGLIP2_MODEL_VERSION);
        assert_eq!(candidates[0].analysis_path, thumbnail_path);
        let connection = repository.open().expect("reopen database");
        let job_version: String = connection
            .query_row(
                "SELECT analysis_version FROM analysis_jobs
                 WHERE id='siglip2-v4-requeue-job'",
                [],
                |row| row.get(0),
            )
            .expect("read v3 job version");
        assert_eq!(job_version, SIGLIP2_ANALYSIS_VERSION);
    }

    #[test]
    fn successful_empty_semantic_results_are_cached_by_analysis_identity() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, asset_id) = seed_classifiable_asset(&repository, "empty-results-cache");
        let thumbnail_path = temp.path().join("empty-results-grid-640-v1.jpg");
        std::fs::write(&thumbnail_path, b"thumbnail fixture").expect("write thumbnail fixture");
        repository
            .open()
            .expect("open database")
            .execute(
                "INSERT INTO thumbnails(
                    asset_id, cache_path, spec, source_modified_at, source_size, status, updated_at
                 ) SELECT ?1, ?2, ?3, modified_at, file_size, 'ready', ?4
                 FROM assets WHERE id=?1",
                params![
                    asset_id,
                    thumbnail_path.to_string_lossy().into_owned(),
                    crate::imaging::THUMBNAIL_SPEC,
                    now()
                ],
            )
            .expect("insert current thumbnail");

        let candidates = repository
            .create_semantic_job("empty-results-job", library_id, false, None)
            .expect("queue initial analysis");
        assert_eq!(candidates.len(), 1);
        let empty_output = SemanticAnalysisOutput {
            predictions: Vec::new(),
            embedding: Vec::new(),
            raw_similarities: Vec::new(),
        };
        assert_eq!(
            repository
                .save_semantic_results("empty-results-job", &[(&candidates[0], &empty_output)])
                .expect("save successful empty result"),
            (1, 0)
        );
        repository
            .set_semantic_job_status("empty-results-job", "completed")
            .expect("finish initial job");

        let repeated = repository
            .create_semantic_job("empty-results-repeat", library_id, false, None)
            .expect("create repeat job");
        assert!(repeated.is_empty(), "empty predictions are still completed");
        repository
            .set_semantic_job_status("empty-results-repeat", "completed")
            .expect("finish repeat job");

        let mut changed_model = default_semantic_model_metadata();
        changed_model.version.push_str("-changed");
        let changed_model_candidates = repository
            .create_semantic_job_with_semantic_model(
                "empty-results-model-changed",
                library_id,
                false,
                None,
                &changed_model,
                None,
            )
            .expect("model version change queues analysis");
        assert_eq!(changed_model_candidates.len(), 1);
        repository
            .set_semantic_job_status("empty-results-model-changed", "completed")
            .expect("finish model version job");

        let mut changed_analysis = default_semantic_model_metadata();
        changed_analysis.analysis_version.push_str("-changed");
        let changed_analysis_candidates = repository
            .create_semantic_job_with_semantic_model(
                "empty-results-analysis-changed",
                library_id,
                false,
                None,
                &changed_analysis,
                None,
            )
            .expect("analysis version change queues analysis");
        assert_eq!(changed_analysis_candidates.len(), 1);
        repository
            .set_semantic_job_status("empty-results-analysis-changed", "completed")
            .expect("finish analysis version job");

        repository
            .open()
            .expect("open database")
            .execute(
                "UPDATE semantic_embeddings SET taxonomy_version='stale-taxonomy'
                 WHERE asset_id=?1",
                [asset_id],
            )
            .expect("change classification version");
        let changed_taxonomy_candidates = repository
            .create_semantic_job("empty-results-taxonomy-changed", library_id, false, None)
            .expect("taxonomy change queues analysis");
        assert_eq!(changed_taxonomy_candidates.len(), 1);
        repository
            .set_semantic_job_status("empty-results-taxonomy-changed", "completed")
            .expect("finish taxonomy job");

        repository
            .open()
            .expect("open database")
            .execute(
                "UPDATE assets SET fingerprint='changed-empty-result-fingerprint' WHERE id=?1",
                [asset_id],
            )
            .expect("change source fingerprint");
        let changed_fingerprint_candidates = repository
            .create_semantic_job("empty-results-fingerprint-changed", library_id, false, None)
            .expect("fingerprint change queues analysis");
        assert_eq!(changed_fingerprint_candidates.len(), 1);
        assert_eq!(
            changed_fingerprint_candidates[0].fingerprint,
            "changed-empty-result-fingerprint"
        );
    }

    #[test]
    fn forced_reanalysis_keeps_usable_results_and_catalog_state() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, asset_id) = seed_classifiable_asset(&repository, "force-preservation");
        let thumbnail_path = temp.path().join("force-preservation-grid-640-v1.jpg");
        add_semantic_thumbnail_fixture(&repository, asset_id, &thumbnail_path);

        let connection = repository.open().expect("open database");
        connection
            .execute(
                "UPDATE assets SET rating=4, color_label='blue', is_favorite=1 WHERE id=?1",
                [asset_id],
            )
            .expect("seed user marks");
        connection
            .execute(
                "INSERT INTO manual_classification_overrides(
                    asset_id, field, value_json, updated_at
                 ) VALUES(?1, 'primary_category', '\"photo_landscape\"', ?2)",
                params![asset_id, now()],
            )
            .expect("seed manual class override");
        connection
            .execute(
                "INSERT INTO manual_tag_overrides(asset_id, tag_id, state, updated_at)
                 VALUES(?1, 'photo_wildlife', 'remove', ?2)",
                params![asset_id, now()],
            )
            .expect("seed manual tag override");
        connection
            .execute(
                "INSERT INTO collections(name, created_at, updated_at)
                 VALUES('Keep reanalysis fixture', ?1, ?1)",
                [now()],
            )
            .expect("seed collection");
        let collection_id = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO collection_assets(collection_id, asset_id, added_at)
                 VALUES(?1, ?2, ?3)",
                params![collection_id, asset_id, now()],
            )
            .expect("seed collection membership");
        connection
            .execute(
                "INSERT INTO edit_export_plans(
                    id, asset_id, source_fingerprint, target_path, recipe_json,
                    status, created_at
                 ) VALUES('force-preservation-history', ?1, ?2, 'C:\\exports\\photo.jpg', '{}',
                          'preview', ?3)",
                params![asset_id, format!("fingerprint-force-preservation"), now()],
            )
            .expect("seed export history");
        connection
            .execute(
                "INSERT INTO subject_analysis_runs(
                    asset_id, source_fingerprint, model_name, model_version,
                    analysis_version, taxonomy_version, status, error_message, analyzed_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, 'completed', NULL, ?7)",
                params![
                    asset_id,
                    "fingerprint-force-preservation",
                    SUBJECT_MODEL_NAME,
                    SUBJECT_MODEL_VERSION,
                    SUBJECT_ANALYSIS_VERSION,
                    SUBJECT_TAXONOMY_VERSION,
                    now()
                ],
            )
            .expect("seed subject result");
        connection
            .execute(
                "INSERT INTO subject_labels(
                    asset_id, label, display_name, similarity, threshold, model_name,
                    model_version, analysis_version, taxonomy_version, source_fingerprint,
                    generated_at
                 ) VALUES(?1, 'single_person', '单人', 0.91, 0.45, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    asset_id,
                    SUBJECT_MODEL_NAME,
                    SUBJECT_MODEL_VERSION,
                    SUBJECT_ANALYSIS_VERSION,
                    SUBJECT_TAXONOMY_VERSION,
                    "fingerprint-force-preservation",
                    now()
                ],
            )
            .expect("seed subject label");
        drop(connection);

        let model = default_semantic_model_metadata();
        let first = repository
            .create_semantic_job_with_semantic_model(
                "force-preservation-failure",
                library_id,
                true,
                None,
                &model,
                None,
            )
            .expect("force includes already completed result");
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].id, asset_id);
        assert_eq!(first[0].analysis_path, thumbnail_path);
        repository
            .mark_semantic_item_running("force-preservation-failure", asset_id)
            .expect("mark forced analysis running");
        repository
            .fail_semantic_item(
                "force-preservation-failure",
                asset_id,
                "synthetic analysis failure",
            )
            .expect("record failed forced analysis");
        repository
            .save_subject_failure(&first[0], "synthetic subject failure")
            .expect("record subject failure without replacing old success");
        let connection = repository.open().expect("open after failure");
        let (semantic_status, automatic_topic_count, subject_status, subject_label_count): (
            String,
            i64,
            String,
            i64,
        ) = connection
            .query_row(
                "SELECT a.semantic_status,
                        (SELECT COUNT(*) FROM semantic_labels sl
                         WHERE sl.asset_id=a.id AND sl.is_manual=0),
                        (SELECT status FROM subject_analysis_runs sar
                         WHERE sar.asset_id=a.id AND sar.model_name=?2
                           AND sar.model_version=?3 AND sar.analysis_version=?4
                           AND sar.taxonomy_version=?5),
                        (SELECT COUNT(*) FROM subject_labels sl WHERE sl.asset_id=a.id)
                 FROM assets a WHERE a.id=?1",
                params![
                    asset_id,
                    SUBJECT_MODEL_NAME,
                    SUBJECT_MODEL_VERSION,
                    SUBJECT_ANALYSIS_VERSION,
                    SUBJECT_TAXONOMY_VERSION
                ],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .expect("read results after failure");
        assert_eq!(semantic_status, "completed");
        assert_eq!(automatic_topic_count, 2);
        assert_eq!(subject_status, "completed");
        assert_eq!(subject_label_count, 1);
        drop(connection);
        repository
            .set_semantic_job_status("force-preservation-failure", "failed")
            .expect("finish failure job");

        let cancelled = repository
            .create_semantic_job_with_semantic_model(
                "force-preservation-cancel",
                library_id,
                true,
                None,
                &model,
                None,
            )
            .expect("start another force run");
        assert_eq!(cancelled.len(), 1);
        assert!(
            repository
                .cancel_semantic_job_if_active("force-preservation-cancel")
                .expect("cancel forced analysis")
        );
        let connection = repository.open().expect("open after cancellation");
        let semantic_status: String = connection
            .query_row(
                "SELECT semantic_status FROM assets WHERE id=?1",
                [asset_id],
                |row| row.get(0),
            )
            .expect("read status after cancellation");
        assert_eq!(semantic_status, "completed");
        drop(connection);

        let connection = repository
            .open()
            .expect("open for manual collision fixture");
        connection
            .execute(
                "UPDATE semantic_labels SET is_manual=1
                 WHERE asset_id=?1 AND label='landscape' AND is_manual=0",
                [asset_id],
            )
            .expect("mark legacy manual label");
        drop(connection);
        let refreshed = repository
            .create_semantic_job_with_semantic_model(
                "force-preservation-success",
                library_id,
                true,
                None,
                &model,
                None,
            )
            .expect("start successful force run");
        let output = SemanticAnalysisOutput {
            predictions: vec![crate::semantic::SemanticPrediction {
                label_id: "landscape".into(),
                display_name: "新风景结果".into(),
                category_group: "scene".into(),
                similarity: 0.70,
                threshold: 0.20,
                is_primary: true,
            }],
            embedding: vec![0.25; 768],
            raw_similarities: Vec::new(),
        };
        assert_eq!(
            repository
                .save_semantic_results("force-preservation-success", &[(&refreshed[0], &output)])
                .expect("replace successful automatic result"),
            (1, 0)
        );
        repository
            .set_semantic_job_status("force-preservation-success", "completed")
            .expect("finish successful job");

        let connection = repository
            .open()
            .expect("open after successful replacement");
        type PreservedCatalogState = (
            i64,
            f64,
            i64,
            String,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            String,
        );
        let (
            manual_count,
            manual_similarity,
            rating,
            color_label,
            favorite,
            tone_count,
            color_count,
            thumbnail_count,
            class_override_count,
            tag_override_count,
            collection_count,
            export_history_count,
            source_path,
        ): PreservedCatalogState = connection
            .query_row(
                "SELECT
                    (SELECT COUNT(*) FROM semantic_labels
                     WHERE asset_id=a.id AND label='landscape' AND is_manual=1),
                    (SELECT similarity FROM semantic_labels
                     WHERE asset_id=a.id AND label='landscape' AND is_manual=1),
                    a.rating, a.color_label, a.is_favorite,
                    (SELECT COUNT(*) FROM tone_features WHERE asset_id=a.id),
                    (SELECT COUNT(*) FROM color_features WHERE asset_id=a.id),
                    (SELECT COUNT(*) FROM thumbnails WHERE asset_id=a.id),
                    (SELECT COUNT(*) FROM manual_classification_overrides WHERE asset_id=a.id),
                    (SELECT COUNT(*) FROM manual_tag_overrides WHERE asset_id=a.id),
                    (SELECT COUNT(*) FROM collection_assets WHERE asset_id=a.id),
                    (SELECT COUNT(*) FROM edit_export_plans WHERE asset_id=a.id),
                    a.absolute_path
                 FROM assets a WHERE a.id=?1",
                [asset_id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                        row.get(7)?,
                        row.get(8)?,
                        row.get(9)?,
                        row.get(10)?,
                        row.get(11)?,
                        row.get(12)?,
                    ))
                },
            )
            .expect("read preserved catalog state");
        assert_eq!(manual_count, 1);
        assert_eq!(manual_similarity, 0.9);
        assert_eq!(rating, 4);
        assert_eq!(color_label, "blue");
        assert_eq!(favorite, 1);
        assert_eq!(tone_count, 1);
        assert_eq!(color_count, 1);
        assert_eq!(thumbnail_count, 1);
        assert_eq!(class_override_count, 1);
        assert_eq!(tag_override_count, 1);
        assert_eq!(collection_count, 1);
        assert_eq!(export_history_count, 1);
        assert_eq!(
            source_path,
            r"C:\fixtures\classification-force-preservation\photo.jpg"
        );
    }

    #[test]
    fn semantic_jobs_reject_only_overlapping_source_scopes() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (parent_id, parent_asset_id) = seed_classifiable_asset(&repository, "scope-parent");
        let (child_id, child_asset_id) = seed_classifiable_asset(&repository, "scope-child");
        let (manual_child_id, manual_child_asset_id) =
            seed_classifiable_asset(&repository, "scope-manual-child");
        let (unrelated_id, unrelated_asset_id) =
            seed_classifiable_asset(&repository, "scope-unrelated");
        for (asset_id, name) in [
            (parent_asset_id, "parent"),
            (child_asset_id, "source-child"),
            (manual_child_asset_id, "manual-child"),
            (unrelated_asset_id, "unrelated"),
        ] {
            add_semantic_thumbnail_fixture(
                &repository,
                asset_id,
                &temp.path().join(format!("{name}-grid-640-v1.jpg")),
            );
        }

        let connection = repository.open().expect("open source-scope database");
        for (library_id, source_path, relation) in [
            (
                child_id,
                r"C:\fixtures\classification-scope-parent\source-child",
                "source",
            ),
            (
                manual_child_id,
                r"C:\fixtures\classification-scope-parent\manual-child",
                "manual",
            ),
        ] {
            let library_identity = identity_key(Path::new(source_path));
            connection
                .execute(
                    "UPDATE libraries SET root_path=?2, source_path=?2,
                         source_identity_key=?3, parent_library_id=?4, parent_relation=?5
                     WHERE id=?1",
                    params![
                        library_id,
                        source_path,
                        library_identity,
                        parent_id,
                        relation
                    ],
                )
                .expect("attach synthetic nested library");
            let asset_path = Path::new(source_path).join("photo.jpg");
            let asset_path_string = asset_path.to_string_lossy().into_owned();
            let asset_identity = identity_key(&asset_path);
            connection
                .execute(
                    "UPDATE assets SET absolute_path=?2, asset_identity_key=?3
                     WHERE id IN (SELECT id FROM assets WHERE library_id=?1)",
                    params![library_id, asset_path_string, asset_identity],
                )
                .expect("move synthetic asset under source root");
        }
        drop(connection);

        let model = default_semantic_model_metadata();
        let parent_candidates = repository
            .create_semantic_job_with_semantic_model(
                "parent-scope-active",
                parent_id,
                true,
                None,
                &model,
                None,
            )
            .expect("queue parent and source child assets");
        assert_eq!(parent_candidates.len(), 2);
        assert!(
            parent_candidates
                .iter()
                .any(|candidate| candidate.id == parent_asset_id)
        );
        assert!(
            parent_candidates
                .iter()
                .any(|candidate| candidate.id == child_asset_id)
        );
        assert!(
            parent_candidates
                .iter()
                .all(|candidate| candidate.id != manual_child_asset_id)
        );
        assert!(
            repository
                .create_semantic_job_with_semantic_model(
                    "child-scope-overlap",
                    child_id,
                    true,
                    None,
                    &model,
                    None,
                )
                .is_err()
        );
        let unrelated_candidates = repository
            .create_semantic_job_with_semantic_model(
                "unrelated-scope-active",
                unrelated_id,
                true,
                None,
                &model,
                None,
            )
            .expect("allow disjoint source scope");
        assert_eq!(unrelated_candidates.len(), 1);
        repository
            .set_semantic_job_status("unrelated-scope-active", "completed")
            .expect("finish unrelated job");
        assert!(
            repository
                .cancel_semantic_job_if_active("parent-scope-active")
                .expect("cancel parent job")
        );

        let child_candidates = repository
            .create_semantic_job_with_semantic_model(
                "child-scope-active",
                child_id,
                true,
                None,
                &model,
                None,
            )
            .expect("queue child scope");
        assert_eq!(child_candidates.len(), 1);
        assert!(
            repository
                .create_semantic_job_with_semantic_model(
                    "parent-scope-overlap",
                    parent_id,
                    true,
                    None,
                    &model,
                    None,
                )
                .is_err()
        );
        repository
            .set_semantic_job_status("child-scope-active", "completed")
            .expect("finish child job");
    }

    #[test]
    fn subject_labels_are_non_primary_and_filterable() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, _) = repository
            .begin_scan("C:\\fixtures\\subject-labels", "subject-labels")
            .expect("begin scan");
        let source_path = "C:\\fixtures\\subject-labels\\portrait.jpg";
        let connection = repository.open().expect("open database");
        connection
            .execute(
                "INSERT INTO assets(
                    library_id, asset_identity_key, absolute_path, relative_path, file_name,
                    extension, file_size, modified_at, fingerprint, file_status, scan_status,
                    analysis_status, first_seen_at, last_seen_at
                 ) VALUES(?1, 'c:/fixtures/subject-labels/portrait.jpg', ?2,
                          'portrait.jpg', 'portrait.jpg', 'jpg', 42, 123, 'subject-fingerprint',
                          'present', 'indexed', 'completed', '2026-08-10T00:00:00Z',
                          '2026-08-10T00:00:00Z')",
                params![library_id, source_path],
            )
            .expect("asset");
        let asset_id = connection.last_insert_rowid();
        let thumbnail_path = temp.path().join("grid-640-v1.jpg");
        std::fs::write(&thumbnail_path, b"thumbnail").expect("write thumbnail fixture");
        connection
            .execute(
                "INSERT INTO thumbnails(
                    asset_id, cache_path, spec, source_modified_at, source_size, status, updated_at
                 ) VALUES(?1, ?2, ?3, 123, 42, 'ready', '2026-08-10T00:00:00Z')",
                params![
                    asset_id,
                    thumbnail_path.to_string_lossy().into_owned(),
                    crate::imaging::THUMBNAIL_SPEC,
                ],
            )
            .expect("thumbnail");
        drop(connection);

        let candidates = repository
            .create_semantic_job("subject-labels-job", library_id, false, None)
            .expect("create semantic job");
        let output = SubjectAnalysisOutput {
            predictions: vec![crate::subject::SubjectPrediction {
                label_id: "single_person".into(),
                display_name: "单人".into(),
                category_group: "subject".into(),
                similarity: 0.91,
                threshold: 0.45,
            }],
            person_crops: Vec::new(),
        };
        repository
            .save_subject_result(&candidates[0], &output)
            .expect("save subject result");

        let detail = repository.get_asset_detail(asset_id).expect("detail");
        assert!(
            detail
                .asset
                .classification
                .primary_category
                .effective
                .is_none()
        );
        let person = detail
            .asset
            .semantic_labels
            .iter()
            .find(|label| label.label_id == "single_person")
            .expect("person label");
        assert_eq!(person.display_name, "单人");
        assert_eq!(person.category_group, "subject");
        assert!(!person.is_primary);
        assert_eq!(
            detail.asset.classification.auxiliary_tags.effective,
            vec!["single_person"]
        );

        let filtered = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                100,
                &AssetFilter {
                    auxiliary_tags: vec!["single_person".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("filter subject label");
        assert_eq!(filtered.total, 1);
    }

    #[test]
    fn legacy_subject_cache_remains_readable_until_successful_rerun_replaces_it() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, asset_id) = seed_classifiable_asset(&repository, "subject-legacy-cache");
        let fingerprint = "fingerprint-subject-legacy-cache";
        let connection = repository.open().expect("open database");
        for (label, display_name) in [
            ("single_person", "单人"),
            ("multiple_people", "多人"),
            ("animal", "动物"),
        ] {
            connection
                .execute(
                    "INSERT INTO subject_labels(
                        asset_id, label, display_name, similarity, threshold, model_name,
                        model_version, analysis_version, taxonomy_version, source_fingerprint,
                        generated_at
                     ) VALUES(?1, ?2, ?3, 0.82, 0.40, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        asset_id,
                        label,
                        display_name,
                        SUBJECT_MODEL_NAME,
                        SUBJECT_MODEL_VERSION,
                        SUBJECT_LEGACY_ANALYSIS_VERSION,
                        SUBJECT_LEGACY_TAXONOMY_VERSION,
                        fingerprint,
                        now(),
                    ],
                )
                .expect("insert legacy subject label");
        }
        connection
            .execute(
                "INSERT INTO subject_analysis_runs(
                    asset_id, source_fingerprint, model_name, model_version,
                    analysis_version, taxonomy_version, status, analyzed_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, 'completed', ?7)",
                params![
                    asset_id,
                    fingerprint,
                    SUBJECT_MODEL_NAME,
                    SUBJECT_MODEL_VERSION,
                    SUBJECT_LEGACY_ANALYSIS_VERSION,
                    SUBJECT_LEGACY_TAXONOMY_VERSION,
                    now(),
                ],
            )
            .expect("insert legacy analysis run");
        drop(connection);

        let legacy_detail = repository
            .get_asset_detail(asset_id)
            .expect("read legacy detail");
        for expected in ["single_person", "multiple_people", "animal"] {
            assert!(
                legacy_detail.asset.semantic_labels.iter().any(|label| {
                    label.category_group == "subject" && label.label_id == expected
                })
            );
        }
        assert!(
            legacy_detail
                .asset
                .classification
                .auxiliary_tags
                .effective
                .contains(&"animal".into())
        );

        let person_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    auxiliary_tags: vec!["single_person".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("filter legacy single-person label");
        assert_eq!(person_filter.total, 1);

        let query = AssetQuery {
            version: ASSET_QUERY_VERSION,
            root: AssetQueryRoot::Source { library_id },
            include_descendants: true,
            filter: AssetFilter::default(),
            sort: AssetSortField::FileName,
            sort_color: None,
            direction: SortDirection::Asc,
            page: 1,
            page_size: 20,
        };
        let page = repository.query_assets(&query).expect("list legacy labels");
        assert!(
            page.items[0]
                .classification
                .auxiliary_tags
                .effective
                .contains(&"single_person".into())
        );
        let groups = repository
            .query_asset_groups(&query, AssetGroupBy::AuxiliaryTag, 1, 20)
            .expect("group legacy labels");
        assert!(
            groups
                .groups
                .iter()
                .any(|group| group.key == "single_person")
        );

        let candidate = SemanticAssetCandidate {
            id: asset_id,
            absolute_path: PathBuf::from("synthetic-source.jpg"),
            analysis_path: PathBuf::from("synthetic-owned-thumbnail.jpg"),
            fingerprint: fingerprint.into(),
            model_name: SUBJECT_MODEL_NAME.into(),
            model_version: SUBJECT_MODEL_VERSION.into(),
            analysis_version: SUBJECT_ANALYSIS_VERSION.into(),
            taxonomy_version: SUBJECT_TAXONOMY_VERSION.into(),
        };
        repository
            .save_subject_result(
                &candidate,
                &SubjectAnalysisOutput {
                    predictions: Vec::new(),
                    person_crops: Vec::new(),
                },
            )
            .expect("save successful empty current result");

        let current_detail = repository
            .get_asset_detail(asset_id)
            .expect("read current detail");
        assert!(
            !current_detail
                .asset
                .semantic_labels
                .iter()
                .any(|label| label.category_group == "subject")
        );
        assert!(
            current_detail
                .asset
                .classification
                .auxiliary_tags
                .effective
                .is_empty()
        );
        assert_eq!(
            repository
                .list_assets(
                    library_id,
                    AssetSortField::FileName,
                    SortDirection::Asc,
                    1,
                    20,
                    &AssetFilter {
                        auxiliary_tags: vec!["single_person".into()],
                        ..AssetFilter::default()
                    },
                )
                .expect("filter after current empty result")
                .total,
            0
        );
        let current_groups = repository
            .query_asset_groups(&query, AssetGroupBy::AuxiliaryTag, 1, 20)
            .expect("group after current empty result");
        assert!(
            !current_groups
                .groups
                .iter()
                .any(|group| group.key == "single_person")
        );
        let remaining_legacy_rows: i64 = repository
            .open()
            .expect("open after replacement")
            .query_row(
                "SELECT COUNT(*) FROM subject_labels
                 WHERE asset_id=?1 AND analysis_version=?2 AND taxonomy_version=?3",
                params![
                    asset_id,
                    SUBJECT_LEGACY_ANALYSIS_VERSION,
                    SUBJECT_LEGACY_TAXONOMY_VERSION,
                ],
                |row| row.get(0),
            )
            .expect("count old cache rows");
        assert_eq!(remaining_legacy_rows, 0);
    }

    #[test]
    fn canonical_filters_match_current_legacy_labels_and_effective_manual_tags() {
        fn insert_asset(
            connection: &Connection,
            library_id: i64,
            file_name: &str,
            fingerprint: &str,
        ) -> i64 {
            let absolute_path = format!(r"C:\fixtures\canonical-filter\{file_name}");
            let timestamp = now();
            connection
                .execute(
                    "INSERT INTO assets(
                        library_id, asset_identity_key, absolute_path, relative_path, file_name,
                        extension, file_size, modified_at, fingerprint, file_status, scan_status,
                        analysis_status, semantic_status, first_seen_at, last_seen_at
                     ) VALUES(?1, ?2, ?3, ?4, ?4, 'jpg', 42, 123, ?5, 'present', 'indexed',
                              'completed', 'completed', ?6, ?6)",
                    params![
                        library_id,
                        identity_key(Path::new(&absolute_path)),
                        absolute_path,
                        file_name,
                        fingerprint,
                        timestamp
                    ],
                )
                .expect("insert canonical-filter asset");
            connection.last_insert_rowid()
        }

        fn insert_topic_label(
            connection: &Connection,
            asset_id: i64,
            label: &str,
            model_version: &str,
            analysis_version: &str,
            taxonomy_version: &str,
            source_fingerprint: &str,
        ) {
            connection
                .execute(
                    "INSERT INTO semantic_labels(
                        asset_id, label, display_name, similarity, threshold, model_name,
                        model_version, analysis_version, taxonomy_version, category_group,
                        generated_at, source_fingerprint, is_primary, is_manual
                     ) VALUES(?1, ?2, ?2, 0.91, 0.2, ?3, ?4, ?5, ?6, 'scene', ?7, ?8, 1, 0)",
                    params![
                        asset_id,
                        label,
                        SIGLIP2_MODEL_NAME,
                        model_version,
                        analysis_version,
                        taxonomy_version,
                        now(),
                        source_fingerprint
                    ],
                )
                .expect("insert topic fixture label");
        }

        fn insert_subject_label(
            connection: &Connection,
            asset_id: i64,
            label: &str,
            model_version: &str,
            analysis_version: &str,
            taxonomy_version: &str,
            source_fingerprint: &str,
        ) {
            connection
                .execute(
                    "INSERT INTO subject_labels(
                        asset_id, label, display_name, similarity, threshold, model_name,
                        model_version, analysis_version, taxonomy_version, source_fingerprint,
                        generated_at
                     ) VALUES(?1, ?2, ?2, 0.91, 0.45, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        asset_id,
                        label,
                        SUBJECT_MODEL_NAME,
                        model_version,
                        analysis_version,
                        taxonomy_version,
                        source_fingerprint,
                        now()
                    ],
                )
                .expect("insert subject fixture label");
        }

        fn insert_subject_run(
            connection: &Connection,
            asset_id: i64,
            fingerprint: &str,
            analysis_version: &str,
            taxonomy_version: &str,
            status: &str,
        ) {
            connection
                .execute(
                    "INSERT INTO subject_analysis_runs(
                         asset_id, source_fingerprint, model_name, model_version,
                         analysis_version, taxonomy_version, status, error_message, analyzed_at
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?8)",
                    params![
                        asset_id,
                        fingerprint,
                        SUBJECT_MODEL_NAME,
                        SUBJECT_MODEL_VERSION,
                        analysis_version,
                        taxonomy_version,
                        status,
                        now(),
                    ],
                )
                .expect("insert subject run fixture");
        }

        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, person_asset_id) =
            seed_classifiable_asset(&repository, "canonical-filter-person");
        let connection = repository.open().expect("open fixture database");
        let person_fingerprint = "fingerprint-canonical-filter-person";
        let portrait_asset_id = insert_asset(
            &connection,
            library_id,
            "portrait.jpg",
            "fingerprint-canonical-filter-portrait",
        );
        let animal_asset_id = insert_asset(
            &connection,
            library_id,
            "animal.jpg",
            "fingerprint-canonical-filter-animal",
        );
        let stale_asset_id = insert_asset(
            &connection,
            library_id,
            "stale.jpg",
            "fingerprint-canonical-filter-stale",
        );
        let plant_asset_id = insert_asset(
            &connection,
            library_id,
            "plant.jpg",
            "fingerprint-canonical-filter-plant",
        );
        let potted_asset_id = insert_asset(
            &connection,
            library_id,
            "potted-legacy.jpg",
            "fingerprint-canonical-filter-potted-legacy",
        );
        let both_plants_asset_id = insert_asset(
            &connection,
            library_id,
            "both-plants.jpg",
            "fingerprint-canonical-filter-both-plants",
        );
        let one_removed_asset_id = insert_asset(
            &connection,
            library_id,
            "one-plant-removed.jpg",
            "fingerprint-canonical-filter-one-plant-removed",
        );
        let removed_all_asset_id = insert_asset(
            &connection,
            library_id,
            "removed-all.jpg",
            "fingerprint-canonical-filter-removed-all",
        );
        let empty_completed_asset_id = insert_asset(
            &connection,
            library_id,
            "empty-completed.jpg",
            "fingerprint-canonical-filter-empty-completed",
        );
        let manual_added_asset_id = insert_asset(
            &connection,
            library_id,
            "manual-added.jpg",
            "fingerprint-canonical-filter-manual-added",
        );
        let failed_asset_id = insert_asset(
            &connection,
            library_id,
            "failed.jpg",
            "fingerprint-canonical-filter-failed",
        );
        let unanalysed_asset_id = insert_asset(
            &connection,
            library_id,
            "unanalysed.jpg",
            "fingerprint-canonical-filter-unanalysed",
        );

        insert_subject_label(
            &connection,
            plant_asset_id,
            "plant",
            SUBJECT_MODEL_VERSION,
            SUBJECT_ANALYSIS_VERSION,
            SUBJECT_TAXONOMY_VERSION,
            "fingerprint-canonical-filter-plant",
        );
        insert_subject_run(
            &connection,
            plant_asset_id,
            "fingerprint-canonical-filter-plant",
            SUBJECT_ANALYSIS_VERSION,
            SUBJECT_TAXONOMY_VERSION,
            "completed",
        );
        insert_subject_label(
            &connection,
            potted_asset_id,
            "potted_plant",
            SUBJECT_MODEL_VERSION,
            SUBJECT_LEGACY_ANALYSIS_VERSION,
            SUBJECT_LEGACY_TAXONOMY_VERSION,
            "fingerprint-canonical-filter-potted-legacy",
        );
        insert_subject_run(
            &connection,
            potted_asset_id,
            "fingerprint-canonical-filter-potted-legacy",
            SUBJECT_LEGACY_ANALYSIS_VERSION,
            SUBJECT_LEGACY_TAXONOMY_VERSION,
            "completed",
        );
        for (asset_id, fingerprint) in [
            (
                both_plants_asset_id,
                "fingerprint-canonical-filter-both-plants",
            ),
            (
                one_removed_asset_id,
                "fingerprint-canonical-filter-one-plant-removed",
            ),
        ] {
            insert_subject_label(
                &connection,
                asset_id,
                "plant",
                SUBJECT_MODEL_VERSION,
                SUBJECT_ANALYSIS_VERSION,
                SUBJECT_TAXONOMY_VERSION,
                fingerprint,
            );
            insert_subject_label(
                &connection,
                asset_id,
                "potted_plant",
                SUBJECT_MODEL_VERSION,
                SUBJECT_ANALYSIS_VERSION,
                SUBJECT_TAXONOMY_VERSION,
                fingerprint,
            );
            insert_subject_run(
                &connection,
                asset_id,
                fingerprint,
                SUBJECT_ANALYSIS_VERSION,
                SUBJECT_TAXONOMY_VERSION,
                "completed",
            );
        }
        for (asset_id, fingerprint) in [
            (
                removed_all_asset_id,
                "fingerprint-canonical-filter-removed-all",
            ),
            (
                empty_completed_asset_id,
                "fingerprint-canonical-filter-empty-completed",
            ),
            (
                manual_added_asset_id,
                "fingerprint-canonical-filter-manual-added",
            ),
        ] {
            insert_subject_run(
                &connection,
                asset_id,
                fingerprint,
                SUBJECT_ANALYSIS_VERSION,
                SUBJECT_TAXONOMY_VERSION,
                "completed",
            );
        }
        insert_subject_label(
            &connection,
            removed_all_asset_id,
            "plant",
            SUBJECT_MODEL_VERSION,
            SUBJECT_ANALYSIS_VERSION,
            SUBJECT_TAXONOMY_VERSION,
            "fingerprint-canonical-filter-removed-all",
        );
        insert_subject_run(
            &connection,
            failed_asset_id,
            "fingerprint-canonical-filter-failed",
            SUBJECT_ANALYSIS_VERSION,
            SUBJECT_TAXONOMY_VERSION,
            "failed",
        );
        for (asset_id, tag_id, state) in [
            (one_removed_asset_id, "potted_plant", "remove"),
            (removed_all_asset_id, "plant", "remove"),
            (manual_added_asset_id, "potted_plant", "add"),
        ] {
            connection
                .execute(
                    "INSERT INTO manual_tag_overrides(asset_id, tag_id, state, updated_at)
                     VALUES(?1, ?2, ?3, ?4)",
                    params![asset_id, tag_id, state, now()],
                )
                .expect("insert subject override fixture");
        }

        for asset in [
            (portrait_asset_id, "fingerprint-canonical-filter-portrait"),
            (animal_asset_id, "fingerprint-canonical-filter-animal"),
        ] {
            insert_topic_label(
                &connection,
                asset.0,
                "landscape",
                SIGLIP2_MODEL_VERSION,
                SIGLIP2_ANALYSIS_VERSION,
                TAXONOMY_VERSION,
                asset.1,
            );
        }
        insert_subject_label(
            &connection,
            person_asset_id,
            "person",
            SUBJECT_MODEL_VERSION,
            SUBJECT_ANALYSIS_VERSION,
            SUBJECT_TAXONOMY_VERSION,
            person_fingerprint,
        );
        insert_subject_label(
            &connection,
            portrait_asset_id,
            "portrait",
            SUBJECT_MODEL_VERSION,
            SUBJECT_ANALYSIS_VERSION,
            SUBJECT_TAXONOMY_VERSION,
            "fingerprint-canonical-filter-portrait",
        );
        insert_subject_label(
            &connection,
            animal_asset_id,
            "pet",
            SUBJECT_MODEL_VERSION,
            SUBJECT_ANALYSIS_VERSION,
            SUBJECT_TAXONOMY_VERSION,
            "fingerprint-canonical-filter-animal",
        );

        let stale_model_version = format!("{SIGLIP2_MODEL_VERSION}-stale");
        let stale_analysis_version = format!("{SIGLIP2_ANALYSIS_VERSION}-stale");
        let stale_taxonomy_version = format!("{TAXONOMY_VERSION}-stale");
        let stale_subject_model_version = format!("{SUBJECT_MODEL_VERSION}-stale");
        let stale_subject_analysis_version = format!("{SUBJECT_ANALYSIS_VERSION}-stale");
        let stale_subject_taxonomy_version = format!("{SUBJECT_TAXONOMY_VERSION}-stale");
        for (label, model_version, analysis_version, taxonomy_version, fingerprint) in [
            (
                "landscape",
                SIGLIP2_MODEL_VERSION,
                stale_analysis_version.as_str(),
                TAXONOMY_VERSION,
                "fingerprint-canonical-filter-stale",
            ),
            (
                "street",
                SIGLIP2_MODEL_VERSION,
                SIGLIP2_ANALYSIS_VERSION,
                stale_taxonomy_version.as_str(),
                "fingerprint-canonical-filter-stale",
            ),
            (
                "architecture",
                stale_model_version.as_str(),
                SIGLIP2_ANALYSIS_VERSION,
                TAXONOMY_VERSION,
                "fingerprint-canonical-filter-stale",
            ),
            (
                "abstract",
                SIGLIP2_MODEL_VERSION,
                SIGLIP2_ANALYSIS_VERSION,
                TAXONOMY_VERSION,
                "different-source-fingerprint",
            ),
        ] {
            insert_topic_label(
                &connection,
                stale_asset_id,
                label,
                model_version,
                analysis_version,
                taxonomy_version,
                fingerprint,
            );
        }
        for (label, model_version, analysis_version, taxonomy_version, fingerprint) in [
            (
                "person",
                stale_subject_model_version.as_str(),
                SUBJECT_ANALYSIS_VERSION,
                SUBJECT_TAXONOMY_VERSION,
                "fingerprint-canonical-filter-stale",
            ),
            (
                "portrait",
                SUBJECT_MODEL_VERSION,
                stale_subject_analysis_version.as_str(),
                SUBJECT_TAXONOMY_VERSION,
                "fingerprint-canonical-filter-stale",
            ),
            (
                "group",
                SUBJECT_MODEL_VERSION,
                SUBJECT_ANALYSIS_VERSION,
                stale_subject_taxonomy_version.as_str(),
                "fingerprint-canonical-filter-stale",
            ),
            (
                "pet",
                SUBJECT_MODEL_VERSION,
                SUBJECT_ANALYSIS_VERSION,
                SUBJECT_TAXONOMY_VERSION,
                "different-source-fingerprint",
            ),
        ] {
            insert_subject_label(
                &connection,
                stale_asset_id,
                label,
                model_version,
                analysis_version,
                taxonomy_version,
                fingerprint,
            );
        }
        drop(connection);

        let person_detail = repository
            .get_asset_detail(person_asset_id)
            .expect("person detail");
        assert_eq!(
            person_detail
                .asset
                .classification
                .primary_category
                .effective
                .as_deref(),
            Some("photo_landscape")
        );
        assert_eq!(
            person_detail.asset.classification.auxiliary_tags.effective,
            vec!["single_person"]
        );
        assert_eq!(
            repository
                .get_asset_detail(portrait_asset_id)
                .expect("portrait detail")
                .asset
                .classification
                .auxiliary_tags
                .effective,
            vec!["single_person"]
        );
        assert_eq!(
            repository
                .get_asset_detail(animal_asset_id)
                .expect("animal detail")
                .asset
                .classification
                .auxiliary_tags
                .effective,
            vec!["animal"]
        );
        let stale_detail = repository
            .get_asset_detail(stale_asset_id)
            .expect("stale detail");
        assert!(stale_detail.asset.semantic_labels.is_empty());
        assert_eq!(
            stale_detail.asset.classification.primary_category.effective,
            None
        );
        assert!(
            stale_detail
                .asset
                .classification
                .auxiliary_tags
                .effective
                .is_empty()
        );

        let topic_page_one = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                1,
                &AssetFilter {
                    primary_categories: vec!["photo_landscape".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("canonical topic page one");
        let topic_page_two = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                2,
                1,
                &AssetFilter {
                    primary_categories: vec!["photo_landscape".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("canonical topic page two");
        assert_eq!(topic_page_one.total, 3);
        assert_eq!(topic_page_one.items.len(), 1);
        assert_eq!(topic_page_two.total, 3);
        assert_eq!(topic_page_two.items.len(), 1);
        assert_ne!(topic_page_one.items[0].id, topic_page_two.items[0].id);
        let topic_page_three = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                3,
                1,
                &AssetFilter {
                    primary_categories: vec!["photo_landscape".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("canonical topic page three");
        assert_eq!(topic_page_three.total, 3);
        assert_eq!(topic_page_three.items.len(), 1);
        assert!(
            ![
                topic_page_one.items[0].id,
                topic_page_two.items[0].id,
                topic_page_three.items[0].id,
            ]
            .contains(&stale_asset_id)
        );

        let person_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    auxiliary_tags: vec!["single_person".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("canonical subject filter");
        assert_eq!(person_filter.total, 2);
        assert!(
            person_filter
                .items
                .iter()
                .all(|item| item.id != stale_asset_id)
        );
        let any_subject_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    auxiliary_tags: vec!["single_person".into(), "animal".into()],
                    semantic_match: SemanticMatchMode::Any,
                    ..AssetFilter::default()
                },
            )
            .expect("any canonical subject filter");
        assert_eq!(any_subject_filter.total, 3);
        let all_subject_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    auxiliary_tags: vec!["single_person".into(), "animal".into()],
                    semantic_match: SemanticMatchMode::All,
                    ..AssetFilter::default()
                },
            )
            .expect("all canonical subject filter");
        assert_eq!(all_subject_filter.total, 0);

        repository
            .update_tag_override(person_asset_id, "portrait", Some("remove"))
            .expect("remove legacy person alias");
        let detail = repository
            .update_tag_override(animal_asset_id, "portrait", Some("add"))
            .expect("add legacy person alias");
        assert!(
            detail
                .asset
                .classification
                .auxiliary_tags
                .effective
                .contains(&"single_person".to_owned())
        );
        let detail = repository
            .update_tag_override(animal_asset_id, "single_person", Some("remove"))
            .expect("also remove canonical person alias");
        assert!(
            detail
                .asset
                .classification
                .auxiliary_tags
                .effective
                .contains(&"single_person".to_owned()),
            "remove is applied first; a matching add is applied afterward and wins"
        );
        let effective_person_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    auxiliary_tags: vec!["single_person".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("filter effective manual subject tags");
        assert_eq!(effective_person_filter.total, 2);
        assert!(
            effective_person_filter
                .items
                .iter()
                .all(|item| item.id != person_asset_id && item.id != stale_asset_id)
        );
        assert!(
            effective_person_filter
                .items
                .iter()
                .any(|item| item.id == portrait_asset_id)
        );
        assert!(
            effective_person_filter
                .items
                .iter()
                .any(|item| item.id == animal_asset_id)
        );
        assert_eq!(
            repository
                .list_assets(
                    library_id,
                    AssetSortField::FileName,
                    SortDirection::Asc,
                    1,
                    20,
                    &AssetFilter {
                        auxiliary_tags: vec!["multiple_people".into()],
                        ..AssetFilter::default()
                    },
                )
                .expect("stale group alias is not filterable")
                .total,
            0
        );

        let subject_groups = repository
            .list_semantic_groups(library_id)
            .expect("subject facet counts");
        let scoped_query = capture_query(
            AssetQueryRoot::Source { library_id },
            AssetFilter {
                search: Some("plant".into()),
                auxiliary_tags: vec!["cat".into()],
                ..AssetFilter::default()
            },
        );
        let scoped_counts = repository
            .query_subject_counts(&scoped_query)
            .expect("scoped subject counts");
        let mut plant_query = scoped_query.clone();
        plant_query.filter.auxiliary_tags = vec!["plant".into()];
        let ids = repository
            .query_matching_asset_ids(&plant_query)
            .expect("all matching IDs");
        assert!(ids.len() > plant_query.page_size as usize);
        assert_eq!(
            scoped_counts
                .iter()
                .find(|group| group.label_id == "plant")
                .map(|group| group.asset_count),
            Some(ids.len() as i64)
        );
        assert_eq!(
            scoped_counts
                .iter()
                .find(|group| group.label_id == "cat")
                .map(|group| group.asset_count),
            Some(0)
        );
        let all_query = capture_query(AssetQueryRoot::All, AssetFilter::default());
        let all_counts = repository
            .query_subject_counts(&all_query)
            .expect("all subject counts");
        let excluded_query = AssetQuery {
            filter: AssetFilter {
                excluded_auxiliary_tags: vec!["plant".into()],
                ..AssetFilter::default()
            },
            ..all_query.clone()
        };
        assert_eq!(
            repository
                .query_subject_counts(&excluded_query)
                .expect("counts ignore excluded subjects"),
            all_counts
        );
        let excluded_ids = repository
            .query_matching_asset_ids(&excluded_query)
            .expect("excluded subjects");
        assert!(!excluded_ids.contains(&plant_asset_id));
        assert!(!excluded_ids.contains(&both_plants_asset_id));
        for id in [
            "plant",
            "single_person",
            "multiple_people",
            SUBJECT_UNKNOWN_FILTER_ID,
        ] {
            let mut option = all_query.clone();
            option.filter.auxiliary_tags = vec![id.into()];
            let matching = repository
                .query_matching_asset_ids(&option)
                .expect("matching subject IDs");
            assert_eq!(
                all_counts
                    .iter()
                    .find(|group| group.label_id == id)
                    .map(|group| group.asset_count),
                Some(matching.len() as i64),
                "{id}"
            );
        }
        assert_eq!(
            subject_groups
                .iter()
                .find(|group| group.label_id == "plant")
                .map(|group| group.asset_count),
            Some(5),
            "plant and potted-plant aliases count each effective asset once"
        );
        assert_eq!(
            subject_groups
                .iter()
                .find(|group| group.label_id == SUBJECT_UNKNOWN_FILTER_ID)
                .map(|group| (group.display_name.as_str(), group.asset_count)),
            Some(("未知", 2)),
            "only completed analyses without effective tags count as unknown"
        );

        let plant_page_one = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                2,
                &AssetFilter {
                    auxiliary_tags: vec!["plant".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("combined plant filter page one");
        let plant_page_two = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                2,
                2,
                &AssetFilter {
                    auxiliary_tags: vec!["potted_plant".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("legacy potted-plant filter page two");
        let plant_page_three = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                3,
                2,
                &AssetFilter {
                    auxiliary_tags: vec!["plant".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("combined plant filter page three");
        assert_eq!(plant_page_one.total, 5);
        assert_eq!(plant_page_two.total, 5);
        assert_eq!(plant_page_three.total, 5);
        assert_eq!(plant_page_one.items.len(), 2);
        assert_eq!(plant_page_two.items.len(), 2);
        assert_eq!(plant_page_three.items.len(), 1);

        let unknown_page_one = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                1,
                &AssetFilter {
                    auxiliary_tags: vec![SUBJECT_UNKNOWN_FILTER_ID.into()],
                    ..AssetFilter::default()
                },
            )
            .expect("unknown subject filter");
        let unknown_page_two = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                2,
                1,
                &AssetFilter {
                    auxiliary_tags: vec![SUBJECT_UNKNOWN_FILTER_ID.into()],
                    ..AssetFilter::default()
                },
            )
            .expect("unknown subject filter page two");
        assert_eq!(unknown_page_one.total, 2);
        assert_eq!(unknown_page_two.total, 2);
        assert_eq!(unknown_page_one.items.len(), 1);
        assert_eq!(unknown_page_two.items.len(), 1);
        let unknown_ids = [unknown_page_one.items[0].id, unknown_page_two.items[0].id];
        assert!(unknown_ids.contains(&removed_all_asset_id));
        assert!(unknown_ids.contains(&empty_completed_asset_id));
        assert!(!unknown_ids.contains(&manual_added_asset_id));
        assert!(!unknown_ids.contains(&failed_asset_id));
        assert!(!unknown_ids.contains(&unanalysed_asset_id));
        let any_plant_or_unknown = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    auxiliary_tags: vec!["plant".into(), SUBJECT_UNKNOWN_FILTER_ID.into()],
                    semantic_match: SemanticMatchMode::Any,
                    ..AssetFilter::default()
                },
            )
            .expect("any plant or unknown");
        let all_plant_and_unknown = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    auxiliary_tags: vec!["plant".into(), SUBJECT_UNKNOWN_FILTER_ID.into()],
                    semantic_match: SemanticMatchMode::All,
                    ..AssetFilter::default()
                },
            )
            .expect("all plant and unknown");
        assert_eq!(any_plant_or_unknown.total, 7);
        assert_eq!(all_plant_and_unknown.total, 0);
    }

    #[test]
    fn identity_backfill_merges_asset_state_and_all_user_relations() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (first_library, _) = repository
            .begin_scan("C:\\fixtures\\merge-first", "merge-first")
            .expect("first library");
        repository
            .cancel_scan("merge-first", first_library)
            .expect("cancel first library");
        let (second_library, _) = repository
            .begin_scan("D:\\fixtures\\merge-second", "merge-second")
            .expect("second library");
        repository
            .cancel_scan("merge-second", second_library)
            .expect("cancel second library");

        let connection = repository.open().expect("open database");
        connection
            .execute("DROP INDEX idx_assets_identity", [])
            .expect("allow duplicate identities for migration fixture");
        let identity = "c:/fixtures/merged/photo.jpg";
        connection
            .execute(
                "INSERT INTO assets(
                    library_id, asset_identity_key, absolute_path, relative_path, file_name,
                    extension, file_size, modified_at, fingerprint, file_status, scan_status,
                    analysis_status, first_seen_at, last_seen_at, last_seen_scan, rating,
                    color_label, is_favorite
                 ) VALUES(?1, ?2, ?3, 'photo.jpg', 'photo.jpg', 'jpg', 100, 1, 'same',
                          'missing', 'indexed', 'completed', '2026-08-01T00:00:00Z',
                          '2026-08-01T00:00:00Z', 1, 5, 'purple', 0)",
                params![first_library, identity, "C:\\fixtures\\merged\\photo.jpg"],
            )
            .expect("first duplicate asset");
        let first_asset = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO assets(
                    library_id, asset_identity_key, absolute_path, relative_path, file_name,
                    extension, file_size, modified_at, fingerprint, file_status, scan_status,
                    analysis_status, first_seen_at, last_seen_at, last_seen_scan, rating,
                    color_label, is_favorite
                 ) VALUES(?1, ?2, ?3, 'photo.jpg', 'photo.jpg', 'jpg', 100, 1, 'same',
                          'present', 'indexed', 'completed', '2026-08-02T00:00:00Z',
                          '2026-08-02T00:00:00Z', 2, 1, NULL, 1)",
                params![second_library, identity, "D:\\fixtures\\merged\\photo.jpg"],
            )
            .expect("second duplicate asset");
        let second_asset = connection.last_insert_rowid();

        connection
            .execute(
                "INSERT INTO asset_library_assignments(asset_id, library_id, assigned_at)
                 VALUES(?1, ?2, '2026-08-03T00:00:00Z')",
                params![first_asset, second_library],
            )
            .expect("asset assignment");
        connection
            .execute(
                "INSERT INTO manual_classification_overrides(
                    asset_id, field, value_json, updated_at
                 ) VALUES(?1, 'primary_category', 'product', '2026-08-03T00:00:00Z')",
                [first_asset],
            )
            .expect("classification override");
        connection
            .execute(
                "INSERT INTO manual_tag_overrides(asset_id, tag_id, state, updated_at)
                 VALUES(?1, 'favorite', 'add', '2026-08-03T00:00:00Z')",
                [first_asset],
            )
            .expect("tag override");
        connection
            .execute(
                "INSERT INTO collections(name, description, created_at, updated_at)
                 VALUES('Merged collection', '', '2026-08-03T00:00:00Z', '2026-08-03T00:00:00Z')",
                [],
            )
            .expect("collection");
        let collection_id = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO collection_assets(collection_id, asset_id, added_at)
                 VALUES(?1, ?2, '2026-08-03T00:00:00Z')",
                params![collection_id, first_asset],
            )
            .expect("collection membership");
        connection
            .execute(
                "INSERT INTO edit_export_plans(
                    id, asset_id, source_fingerprint, target_path, recipe_json,
                    status, created_at
                 ) VALUES('merge-plan', ?1, 'same', 'D:\\exports\\copy.jpg', '{}',
                          'ready', '2026-08-03T00:00:00Z')",
                [first_asset],
            )
            .expect("edit plan");
        connection
            .execute(
                "INSERT INTO face_detections(
                    asset_id, source_fingerprint, bounds_json, confidence,
                    model_name, model_version, created_at
                 ) VALUES(?1, 'same', '{}', 0.9, 'fixture', '1', '2026-08-03T00:00:00Z')",
                [first_asset],
            )
            .expect("face detection");
        drop(connection);

        repository
            .backfill_path_identities()
            .expect("merge duplicate identities");

        let connection = repository.open().expect("reopen database");
        let merged: (i64, i64, Option<String>, bool, String) = connection
            .query_row(
                "SELECT id, rating, color_label, is_favorite, file_status
                 FROM assets WHERE asset_identity_key=?1",
                [identity],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .expect("merged asset");
        assert_eq!(merged.0, second_asset);
        assert_eq!(merged.1, 5);
        assert_eq!(merged.2.as_deref(), Some("purple"));
        assert!(merged.3);
        assert_eq!(merged.4, "present");
        for (table, column) in [
            ("asset_library_assignments", "asset_id"),
            ("manual_classification_overrides", "asset_id"),
            ("manual_tag_overrides", "asset_id"),
            ("collection_assets", "asset_id"),
            ("edit_export_plans", "asset_id"),
            ("face_detections", "asset_id"),
        ] {
            let count: i64 = connection
                .query_row(
                    &format!("SELECT COUNT(*) FROM {table} WHERE {column}=?1"),
                    [second_asset],
                    |row| row.get(0),
                )
                .expect("merged relation count");
            assert_eq!(count, 1, "missing merged relation in {table}");
        }
        let duplicate_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM assets WHERE id=?1",
                [first_asset],
                |row| row.get(0),
            )
            .expect("duplicate count");
        assert_eq!(duplicate_count, 0);
    }

    #[test]
    fn identity_backfill_merges_duplicate_library_relations() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let connection = repository.open().expect("open database");
        connection
            .execute("DROP INDEX idx_libraries_source_identity", [])
            .expect("allow duplicate library identities for migration fixture");
        connection
            .execute(
                "INSERT INTO libraries(
                    root_path, created_at, name, source_path, source_identity_key,
                    status, last_scan_at, scan_generation, parent_relation
                 ) VALUES('C:\\fixtures\\same-library', '2026-08-01T00:00:00Z',
                          'Old', 'C:\\fixtures\\same-library', 'c:/fixtures/same-library',
                          'error', NULL, 1, 'source')",
                [],
            )
            .expect("first duplicate library");
        connection
            .execute(
                "INSERT INTO libraries(
                    root_path, created_at, name, source_path, source_identity_key,
                    status, last_scan_at, scan_generation, parent_relation
                 ) VALUES('c:\\fixtures\\same-library-alt', '2026-08-02T00:00:00Z',
                          'Current', 'c:\\fixtures\\same-library-alt',
                          'c:/fixtures/same-library', 'ready', '2026-08-02T00:00:00Z',
                          2, 'source')",
                [],
            )
            .expect("second duplicate library");
        let second_library = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO assets(
                    library_id, asset_identity_key, absolute_path, relative_path,
                    file_name, extension, file_size, modified_at, fingerprint,
                    file_status, scan_status, analysis_status, first_seen_at,
                    last_seen_at, last_seen_scan
                 ) VALUES(?1, 'c:/fixtures/same-library/photo.jpg',
                          'C:\\fixtures\\same-library\\photo.jpg', 'photo.jpg',
                          'photo.jpg', 'jpg', 100, 1, 'library-asset', 'present',
                          'indexed', 'completed', '2026-08-02T00:00:00Z',
                          '2026-08-02T00:00:00Z', 2)",
                [second_library],
            )
            .expect("library asset");
        let asset_id = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO asset_library_assignments(asset_id, library_id, assigned_at)
                 VALUES(?1, ?2, '2026-08-03T00:00:00Z')",
                params![asset_id, second_library],
            )
            .expect("library assignment");
        connection
            .execute(
                "INSERT INTO saved_views(
                    name, library_id, query_json, created_at, updated_at
                 ) VALUES('Saved duplicate view', ?1, '{}',
                          '2026-08-03T00:00:00Z', '2026-08-03T00:00:00Z')",
                [second_library],
            )
            .expect("saved view");
        drop(connection);

        repository
            .backfill_path_identities()
            .expect("merge duplicate libraries");

        let connection = repository.open().expect("reopen database");
        let library_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM libraries WHERE source_identity_key=?1",
                ["c:/fixtures/same-library"],
                |row| row.get(0),
            )
            .expect("library count");
        assert_eq!(library_count, 1);
        let remaining_status: String = connection
            .query_row(
                "SELECT status FROM libraries WHERE source_identity_key=?1",
                ["c:/fixtures/same-library"],
                |row| row.get(0),
            )
            .expect("remaining library");
        assert_eq!(remaining_status, "ready");
        let asset_library: i64 = connection
            .query_row(
                "SELECT library_id FROM assets WHERE id=?1",
                [asset_id],
                |row| row.get(0),
            )
            .expect("asset library");
        assert_eq!(asset_library, second_library);
        let assignment_library: i64 = connection
            .query_row(
                "SELECT library_id FROM asset_library_assignments WHERE asset_id=?1",
                [asset_id],
                |row| row.get(0),
            )
            .expect("assignment library");
        assert_eq!(assignment_library, second_library);
        let saved_view_library: i64 = connection
            .query_row(
                "SELECT library_id FROM saved_views WHERE name='Saved duplicate view'",
                [],
                |row| row.get(0),
            )
            .expect("saved view library");
        assert_eq!(saved_view_library, second_library);
    }

    #[test]
    fn library_removal_only_returns_unreferenced_thumbnail_cache_paths() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (first_library, first_generation) = repository
            .begin_scan("C:\\fixtures\\cache-first", "cache-first")
            .expect("first library");
        repository
            .cancel_scan("cache-first", first_library)
            .expect("cancel first library");
        let (second_library, second_generation) = repository
            .begin_scan("D:\\fixtures\\cache-second", "cache-second")
            .expect("second library");
        repository
            .cancel_scan("cache-second", second_library)
            .expect("cancel second library");
        let connection = repository.open().expect("open database");
        for (library_id, generation, identity, path) in [
            (
                first_library,
                first_generation,
                "c:/fixtures/cache-first/photo.jpg",
                "C:\\fixtures\\cache-first\\photo.jpg",
            ),
            (
                second_library,
                second_generation,
                "d:/fixtures/cache-second/photo.jpg",
                "D:\\fixtures\\cache-second\\photo.jpg",
            ),
        ] {
            connection
                .execute(
                    "INSERT INTO assets(
                        library_id, asset_identity_key, absolute_path, relative_path,
                        file_name, extension, file_size, modified_at, fingerprint,
                        file_status, scan_status, analysis_status, first_seen_at,
                        last_seen_at, last_seen_scan
                     ) VALUES(?1, ?2, ?3, 'photo.jpg', 'photo.jpg', 'jpg', 100, 1,
                              'shared-fingerprint', 'present', 'indexed', 'completed',
                              '2026-08-01T00:00:00Z', '2026-08-01T00:00:00Z', ?4)",
                    params![library_id, identity, path, generation],
                )
                .expect("asset");
            let asset_id = connection.last_insert_rowid();
            connection
                .execute(
                    "INSERT INTO thumbnails(
                        asset_id, cache_path, spec, source_modified_at, source_size,
                        status, updated_at
                     ) VALUES(?1, ?2, ?3, 1, 100, 'ready', '2026-08-01T00:00:00Z')",
                    params![
                        asset_id,
                        temp.path().join("shared-thumb.jpg").to_string_lossy(),
                        crate::imaging::THUMBNAIL_SPEC
                    ],
                )
                .expect("shared thumbnail");
        }
        drop(connection);

        let first_removal = repository
            .remove_library_with_reconciliation(first_library)
            .expect("remove first library");
        assert_eq!(first_removal.removed_preview_asset_ids.len(), 1);
        assert!(first_removal.removed_thumbnail_cache_paths.is_empty());

        let second_removal = repository
            .remove_library_with_reconciliation(second_library)
            .expect("remove second library");
        assert_eq!(
            second_removal.removed_thumbnail_cache_paths,
            vec![temp.path().join("shared-thumb.jpg")]
        );
    }

    fn add_semantic_thumbnail_fixture(repository: &Repository, asset_id: i64, path: &Path) {
        std::fs::write(path, b"synthetic application thumbnail").expect("write thumbnail fixture");
        repository
            .open()
            .expect("open thumbnail fixture database")
            .execute(
                "INSERT INTO thumbnails(
                    asset_id, cache_path, spec, source_modified_at, source_size,
                    status, updated_at
                 ) SELECT ?1, ?2, ?3, modified_at, file_size, 'ready', ?4
                   FROM assets WHERE id=?1",
                params![
                    asset_id,
                    path.to_string_lossy().into_owned(),
                    crate::imaging::THUMBNAIL_SPEC,
                    now(),
                ],
            )
            .expect("insert ready thumbnail fixture");
    }

    fn seed_classifiable_asset(repository: &Repository, suffix: &str) -> (i64, i64) {
        let (library_id, _) = repository
            .begin_scan(
                &format!("C:\\fixtures\\classification-{suffix}"),
                &format!("seed-{suffix}"),
            )
            .expect("begin seed scan");
        let connection = repository.open().expect("open seed database");
        let timestamp = now();
        let absolute_path = format!("C:\\fixtures\\classification-{suffix}\\photo.jpg");
        let fingerprint = format!("fingerprint-{suffix}");
        connection
            .execute(
                "INSERT INTO assets(
                    library_id, asset_identity_key, absolute_path, relative_path, file_name,
                    extension, file_size, modified_at, fingerprint, width, height, orientation,
                    file_status, scan_status, analysis_status, semantic_status,
                    first_seen_at, last_seen_at, last_seen_scan
                 ) VALUES(?1, ?2, ?3, 'photo.jpg', 'photo.jpg', 'jpg', 100, 1, ?4,
                          1000, 800, 1, 'present', 'indexed', 'completed', 'completed', ?5, ?5, 1)",
                params![
                    library_id,
                    identity_key(Path::new(&absolute_path)),
                    absolute_path,
                    fingerprint,
                    timestamp
                ],
            )
            .expect("insert seed asset");
        let asset_id: i64 = connection
            .query_row(
                "SELECT id FROM assets WHERE asset_identity_key=?1",
                [identity_key(Path::new(&absolute_path))],
                |row| row.get(0),
            )
            .expect("seed asset id");
        connection
            .execute(
                "INSERT INTO tone_features(
                    asset_id, brightness_mean, contrast, tone_label, algorithm_version, analyzed_at
                 ) VALUES(?1, 0.5, 0.4, 'mid_tone', 'test', ?2)",
                params![asset_id, timestamp],
            )
            .expect("seed tone");
        connection
            .execute(
                "INSERT INTO color_features(
                    asset_id, saturation_mean, chroma_mean, dominant_color_category,
                    dominant_colors_json, saturation_label, algorithm_version, analyzed_at
                 ) VALUES(?1, 0.6, 0.5, 'blue',
                    '{\"algorithmVersion\":\"accent-oklab-v3\",\"coveragePalette\":[
                        {\"rank\":1,\"color\":\"#376BB5\",\"category\":\"blue\",\"areaCoverage\":0.62,\"saliencyCoverage\":0.50,\"localContrast\":0.3,\"chroma\":0.14,\"spatialCoherence\":0.8}
                    ],\"prominentPalette\":[
                        {\"rank\":1,\"color\":\"#E83A2F\",\"category\":\"red\",\"areaCoverage\":0.34,\"saliencyCoverage\":0.46,\"localContrast\":0.5,\"chroma\":0.18,\"spatialCoherence\":0.7},
                        {\"rank\":2,\"color\":\"#376BB5\",\"category\":\"blue\",\"areaCoverage\":0.28,\"saliencyCoverage\":0.29,\"localContrast\":0.3,\"chroma\":0.14,\"spatialCoherence\":0.6}
                    ]}', 'high', 'test', ?2)",
                params![asset_id, timestamp],
            )
            .expect("seed color");
        connection
            .execute(
                "INSERT INTO semantic_labels(
                    asset_id, label, display_name, similarity, threshold, model_name,
                    model_version, analysis_version, taxonomy_version, category_group,
                    generated_at, source_fingerprint, is_primary, is_manual
                 ) VALUES(?1, 'landscape', 'Landscape', 0.9, 0.2, ?2, ?3, ?4, ?5, 'scene', ?6, ?7, 1, 0)",
                params![
                    asset_id,
                    SIGLIP2_MODEL_NAME,
                    SIGLIP2_MODEL_VERSION,
                    SIGLIP2_ANALYSIS_VERSION,
                    TAXONOMY_VERSION,
                    timestamp,
                    fingerprint
                ],
            )
            .expect("seed primary label");
        connection
            .execute(
                "INSERT INTO semantic_labels(
                    asset_id, label, display_name, similarity, threshold, model_name,
                    model_version, analysis_version, taxonomy_version, category_group,
                    generated_at, source_fingerprint, is_primary, is_manual
                 ) VALUES(?1, 'outdoor', 'Outdoor', 0.8, 0.2, ?2, ?3, ?4, ?5, 'context', ?6, ?7, 0, 0)",
                params![
                    asset_id,
                    SIGLIP2_MODEL_NAME,
                    SIGLIP2_MODEL_VERSION,
                    SIGLIP2_ANALYSIS_VERSION,
                    TAXONOMY_VERSION,
                    timestamp,
                    fingerprint
                ],
            )
            .expect("seed auxiliary label");
        connection
            .execute(
                "UPDATE libraries SET status='ready' WHERE id=?1",
                [library_id],
            )
            .expect("finish seed library");
        (library_id, asset_id)
    }

    fn insert_topic_projection_asset(
        connection: &Connection,
        library_id: i64,
        file_name: &str,
        fingerprint: &str,
        semantic_status: &str,
    ) -> i64 {
        let absolute_path = format!(r"C:\fixtures\topic-projection\{file_name}");
        connection
            .execute(
                "INSERT INTO assets(
                    library_id, asset_identity_key, absolute_path, relative_path, file_name,
                    extension, file_size, modified_at, fingerprint, file_status, scan_status,
                    analysis_status, semantic_status, first_seen_at, last_seen_at
                 ) VALUES(?1, ?2, ?3, ?4, ?4, 'jpg', 42, 123, ?5, 'present', 'indexed',
                          'completed', ?6, '2026-08-10T00:00:00Z', '2026-08-10T00:00:00Z')",
                params![
                    library_id,
                    identity_key(Path::new(&absolute_path)),
                    absolute_path,
                    file_name,
                    fingerprint,
                    semantic_status,
                ],
            )
            .expect("insert topic projection fixture asset");
        connection.last_insert_rowid()
    }

    fn insert_topic_projection_primary_label(
        connection: &Connection,
        asset_id: i64,
        label_id: &str,
        analysis_version: &str,
        taxonomy_version: &str,
        source_fingerprint: &str,
        is_manual: bool,
    ) {
        connection
            .execute(
                "INSERT INTO semantic_labels(
                    asset_id, label, display_name, similarity, threshold, model_name,
                    model_version, analysis_version, taxonomy_version, category_group,
                    generated_at, source_fingerprint, is_primary, is_manual
                 ) VALUES(?1, ?2, ?2, 0.95, 0.2, ?3, ?4, ?5, ?6, 'scene', ?7, ?8, 1, ?9)",
                params![
                    asset_id,
                    label_id,
                    SIGLIP2_MODEL_NAME,
                    SIGLIP2_MODEL_VERSION,
                    analysis_version,
                    taxonomy_version,
                    now(),
                    source_fingerprint,
                    i64::from(is_manual),
                ],
            )
            .expect("insert topic projection primary label");
    }

    fn insert_topic_projection_evidence(
        connection: &Connection,
        asset_id: i64,
        analysis_version: &str,
        taxonomy_version: &str,
        source_fingerprint: &str,
        label_id: &str,
    ) {
        connection
            .execute(
                "INSERT INTO semantic_evidence(
                    asset_id, model_name, model_version, analysis_version, taxonomy_version,
                    source_fingerprint, rank, label, display_name, similarity,
                    category_group, generated_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?7, 0.95,
                          'topic_candidate', ?8)",
                params![
                    asset_id,
                    SIGLIP2_MODEL_NAME,
                    SIGLIP2_MODEL_VERSION,
                    analysis_version,
                    taxonomy_version,
                    source_fingerprint,
                    label_id,
                    now(),
                ],
            )
            .expect("insert topic projection evidence");
    }

    fn insert_topic_projection_embedding(
        connection: &Connection,
        asset_id: i64,
        analysis_version: &str,
        taxonomy_version: &str,
        source_fingerprint: &str,
        dimensions: i64,
        vector_blob: &[u8],
    ) {
        connection
            .execute(
                "INSERT INTO semantic_embeddings(
                    asset_id, model_name, model_version, analysis_version, source_fingerprint,
                    dimensions, vector_blob, generated_at, taxonomy_version
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    asset_id,
                    SIGLIP2_MODEL_NAME,
                    SIGLIP2_MODEL_VERSION,
                    analysis_version,
                    source_fingerprint,
                    dimensions,
                    vector_blob,
                    now(),
                    taxonomy_version,
                ],
            )
            .expect("insert topic projection embedding");
    }

    #[test]
    fn hue_range_filter_respects_user_strictness_threshold() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, asset_id) = seed_classifiable_asset(&repository, "hue-strictness");
        let connection = repository.open().expect("open database");
        let palette = serde_json::json!({
            "coveragePalette": [
                {"rank":1,"color":"#E83A2F","category":"red","areaCoverage":0.30,"chroma":0.18},
                {"rank":2,"color":"#376BB5","category":"blue","areaCoverage":0.70,"chroma":0.14}
            ],
            "prominentPalette": [
                {"rank":1,"color":"#E83A2F","category":"red","areaCoverage":0.30,"chroma":0.18}
            ]
        })
        .to_string();
        connection
            .execute(
                "UPDATE color_features
                 SET dominant_colors_json=?1, hue_histogram_json=?2,
                     dominant_color_coverage=?3
                 WHERE asset_id=?4",
                params![palette, "[0.5,0.5,0,0,0,0,0,0,0,0,0,0]", 0.70, asset_id],
            )
            .expect("seed color palette");
        drop(connection);

        let list_with_strictness = |strictness, page| {
            repository
                .list_assets(
                    library_id,
                    AssetSortField::FileName,
                    SortDirection::Asc,
                    page,
                    1,
                    &AssetFilter {
                        color_hue_center: Some(0.0),
                        color_hue_width: Some(15.0),
                        color_hue_strictness: Some(strictness),
                        ..AssetFilter::default()
                    },
                )
                .expect("hue range filter")
        };

        let first_page = list_with_strictness(0.0, 1);
        assert_eq!(first_page.total, 1);
        assert_eq!(first_page.items.len(), 1);
        let second_page = list_with_strictness(0.0, 2);
        assert_eq!(second_page.total, 1);
        assert!(second_page.items.is_empty());
        assert_eq!(list_with_strictness(0.5, 1).total, 1);
        assert_eq!(list_with_strictness(1.0, 1).total, 0);

        let cast_palette = serde_json::json!({
            "coveragePalette": [
                {"rank":1,"color":"#A0A4AA","category":"blue","areaCoverage":1.0,"chroma":0.009}
            ],
            "prominentPalette": []
        })
        .to_string();
        repository
            .open()
            .expect("open database")
            .execute(
                "UPDATE color_features SET dominant_colors_json=?1 WHERE asset_id=?2",
                params![cast_palette, asset_id],
            )
            .expect("seed low-chroma cast palette");
        let cast_results = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                10,
                &AssetFilter {
                    color_hue_center: Some(216.0),
                    color_hue_width: Some(30.0),
                    color_hue_strictness: Some(0.0),
                    ..AssetFilter::default()
                },
            )
            .expect("low-chroma cast query");
        assert_eq!(cast_results.total, 0);
    }

    #[test]
    fn favorite_and_collection_sources_share_the_asset_query_contract() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, asset_id) = seed_classifiable_asset(&repository, "sources");
        let connection = repository.open().expect("open database");
        crate::workflow::set_favorite(&repository, asset_id, true).expect("mark favorite");

        let favorites_query = capture_query(
            AssetQueryRoot::Favorites,
            AssetFilter {
                auxiliary_tags: vec!["plant".into()],
                ..AssetFilter::default()
            },
        );
        let favorite_counts = repository
            .query_subject_counts(&favorites_query)
            .expect("favorite subject counts");
        for group in favorite_counts {
            let mut option = favorites_query.clone();
            option.filter.auxiliary_tags = vec![group.label_id.clone()];
            assert_eq!(
                group.asset_count,
                repository
                    .query_matching_asset_ids(&option)
                    .expect("favorite matching IDs")
                    .len() as i64
            );
        }

        let favorite_page = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                100,
                &AssetFilter {
                    favorite_only: true,
                    ..AssetFilter::default()
                },
            )
            .expect("favorite source");
        assert_eq!(favorite_page.total, 1);

        connection
            .execute(
                "INSERT INTO collections(name, description, created_at, updated_at)
                 VALUES('Source collection', '', ?1, ?1)",
                [now()],
            )
            .expect("create collection");
        let collection_id = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO collection_assets(collection_id, asset_id, added_at)
                 VALUES(?1, ?2, ?3)",
                params![collection_id, asset_id, now()],
            )
            .expect("add collection member");

        let collection_page = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                100,
                &AssetFilter {
                    collection_id: Some(collection_id),
                    ..AssetFilter::default()
                },
            )
            .expect("collection source");
        assert_eq!(collection_page.total, 1);
    }

    #[test]
    fn asset_query_roots_share_paging_and_collection_descendants() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (first_library_id, first_asset_id) =
            seed_classifiable_asset(&repository, "query-root-first");
        let (second_library_id, second_asset_id) =
            seed_classifiable_asset(&repository, "query-root-second");
        crate::workflow::set_favorite(&repository, first_asset_id, true).expect("favorite");

        let connection = repository.open().expect("open database");
        connection
            .execute(
                "INSERT INTO collections(name, description, created_at, updated_at)
                 VALUES('Query parent', '', ?1, ?1)",
                [now()],
            )
            .expect("create parent collection");
        let parent_collection_id = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO collections(
                     name, description, created_at, updated_at, parent_collection_id
                 ) VALUES('Query child', '', ?1, ?1, ?2)",
                params![now(), parent_collection_id],
            )
            .expect("create child collection");
        let child_collection_id = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO collection_assets(collection_id, asset_id, added_at)
                 VALUES(?1, ?2, ?3), (?4, ?5, ?3)",
                params![
                    parent_collection_id,
                    second_asset_id,
                    now(),
                    child_collection_id,
                    first_asset_id
                ],
            )
            .expect("add collection members");
        connection
            .execute(
                "INSERT INTO collection_assets(collection_id, asset_id, added_at)
                 VALUES(?1, ?2, ?3)",
                params![parent_collection_id, first_asset_id, now()],
            )
            .expect("add overlapping parent member");
        drop(connection);

        let query = |root| {
            repository
                .query_assets(&AssetQuery {
                    version: ASSET_QUERY_VERSION,
                    root,
                    include_descendants: true,
                    filter: AssetFilter::default(),
                    sort: AssetSortField::FileName,
                    sort_color: None,
                    direction: SortDirection::Asc,
                    page: 1,
                    page_size: 100,
                })
                .expect("query assets")
        };

        assert_eq!(query(AssetQueryRoot::All).total, 2);
        assert_eq!(
            query(AssetQueryRoot::Source {
                library_id: first_library_id
            })
            .total,
            1
        );
        assert_eq!(query(AssetQueryRoot::Favorites).total, 1);
        let legacy_favorite_page = repository
            .list_assets(
                second_library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                100,
                &AssetFilter {
                    favorite_only: true,
                    ..AssetFilter::default()
                },
            )
            .expect("legacy source favorite query");
        assert_eq!(legacy_favorite_page.total, 0);
        assert_eq!(
            query(AssetQueryRoot::Collection {
                collection_id: parent_collection_id
            })
            .total,
            2
        );

        let direct_collection = repository
            .query_assets(&AssetQuery {
                version: ASSET_QUERY_VERSION,
                root: AssetQueryRoot::Collection {
                    collection_id: parent_collection_id,
                },
                include_descendants: false,
                filter: AssetFilter::default(),
                sort: AssetSortField::FileName,
                sort_color: None,
                direction: SortDirection::Asc,
                page: 1,
                page_size: 100,
            })
            .expect("direct collection query");
        assert_eq!(direct_collection.total, 2);
        assert!(
            direct_collection
                .items
                .iter()
                .any(|asset| asset.id == second_asset_id)
        );
        assert!(
            repository
                .list_assets_for_organization(
                    first_library_id,
                    &AssetFilter {
                        collection_id: Some(parent_collection_id),
                        ..AssetFilter::default()
                    },
                    None,
                )
                .is_err()
        );
        assert!(
            repository
                .list_assets_for_organization(
                    second_library_id,
                    &AssetFilter {
                        favorite_only: true,
                        ..AssetFilter::default()
                    },
                    None,
                )
                .is_err()
        );
    }

    #[test]
    fn asset_group_aggregates_cover_full_query_and_page_members() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (_, first_asset_id) = seed_classifiable_asset(&repository, "group-query-first");
        let (_, second_asset_id) = seed_classifiable_asset(&repository, "group-query-second");
        repository
            .update_asset_rating(first_asset_id, 4)
            .expect("rate first asset");
        repository
            .update_asset_rating(second_asset_id, 2)
            .expect("rate second asset");
        let connection = repository.open().expect("open group fixture");
        for (asset_id, tag_id) in [
            (first_asset_id, "single_person"),
            (second_asset_id, "single_person"),
            (second_asset_id, "animal"),
        ] {
            connection
                .execute(
                    "INSERT INTO manual_tag_overrides(asset_id, tag_id, state, updated_at)
                     VALUES(?1, ?2, 'add', ?3)",
                    params![asset_id, tag_id, now()],
                )
                .expect("add auxiliary group fixture");
        }
        drop(connection);

        let query = AssetQuery {
            version: ASSET_QUERY_VERSION,
            root: AssetQueryRoot::All,
            include_descendants: true,
            filter: AssetFilter::default(),
            sort: AssetSortField::FileName,
            sort_color: None,
            direction: SortDirection::Asc,
            // The aggregate and group members must use the whole query, not
            // this already-loaded browse page.
            page: 2,
            page_size: 1,
        };
        let first_rating_page = repository
            .query_asset_groups(&query, AssetGroupBy::Rating, 1, 1)
            .expect("first rating group page");
        assert_eq!(first_rating_page.global_unique_total, 2);
        assert_eq!(first_rating_page.group_count, 2);
        assert_eq!(first_rating_page.groups[0].key, "2");
        let second_rating_page = repository
            .query_asset_groups(&query, AssetGroupBy::Rating, 2, 1)
            .expect("second rating group page");
        assert_eq!(second_rating_page.groups[0].key, "4");
        assert_eq!(second_rating_page.groups[0].unique_count, 1);
        let rating_members = repository
            .query_assets_in_group(&query, AssetGroupBy::Rating, "4", 1, 1)
            .expect("query rating group members");
        assert_eq!(rating_members.total, 1);
        assert_eq!(rating_members.items[0].id, first_asset_id);

        let auxiliary_groups = repository
            .query_asset_groups(&query, AssetGroupBy::AuxiliaryTag, 1, 20)
            .expect("query auxiliary groups");
        let single_person = auxiliary_groups
            .groups
            .iter()
            .find(|group| group.key == "single_person")
            .expect("single-person group");
        assert_eq!(single_person.unique_count, 2);
        assert_eq!(auxiliary_groups.global_unique_total, 2);
        let second_tag_page = repository
            .query_assets_in_group(&query, AssetGroupBy::AuxiliaryTag, "single_person", 2, 1)
            .expect("query second member of multi-tag group");
        assert_eq!(second_tag_page.total, 2);
        assert_eq!(second_tag_page.items[0].id, second_asset_id);
    }

    #[test]
    fn asset_membership_ignores_browse_page_and_returns_fresh_matches() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (_, first_asset_id) = seed_classifiable_asset(&repository, "membership-first");
        let (_, second_asset_id) = seed_classifiable_asset(&repository, "membership-second");
        repository
            .update_asset_rating(first_asset_id, 4)
            .expect("rate first asset");
        repository
            .update_asset_rating(second_asset_id, 2)
            .expect("rate second asset");
        let query = AssetQuery {
            version: ASSET_QUERY_VERSION,
            root: AssetQueryRoot::All,
            include_descendants: true,
            filter: AssetFilter::default(),
            sort: AssetSortField::FileName,
            sort_color: None,
            direction: SortDirection::Asc,
            page: 70,
            page_size: 1,
        };

        let current = repository
            .query_asset_membership(&query, second_asset_id)
            .expect("query current membership")
            .expect("asset matches the full query outside the loaded page");
        assert_eq!(current.id, second_asset_id);
        assert_eq!(current.rating, 2);

        let restricted_query = AssetQuery {
            filter: AssetFilter {
                ratings: vec![3],
                ..AssetFilter::default()
            },
            ..query
        };
        assert!(
            repository
                .query_asset_membership(&restricted_query, second_asset_id)
                .expect("query nonmatching membership")
                .is_none()
        );
        assert!(
            repository
                .query_asset_membership(&restricted_query, first_asset_id)
                .expect("query matching membership")
                .is_some()
        );
    }

    #[test]
    fn asset_position_counts_only_query_matches_in_browse_order() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (_, first_asset_id) = seed_classifiable_asset(&repository, "position-first");
        let (_, second_asset_id) = seed_classifiable_asset(&repository, "position-second");
        let (_, third_asset_id) = seed_classifiable_asset(&repository, "position-third");
        repository
            .update_asset_rating(second_asset_id, 5)
            .expect("rate second asset");
        let query = AssetQuery {
            version: ASSET_QUERY_VERSION,
            root: AssetQueryRoot::All,
            include_descendants: true,
            filter: AssetFilter::default(),
            sort: AssetSortField::FileName,
            sort_color: None,
            direction: SortDirection::Asc,
            page: 1,
            page_size: 120,
        };

        assert_eq!(
            repository
                .query_asset_position(&query, first_asset_id)
                .expect("position of first asset"),
            Some(0)
        );
        assert_eq!(
            repository
                .query_asset_position(&query, third_asset_id)
                .expect("position of third asset"),
            Some(2)
        );

        let restricted_query = AssetQuery {
            filter: AssetFilter {
                ratings: vec![5],
                ..AssetFilter::default()
            },
            ..query
        };
        assert_eq!(
            repository
                .query_asset_position(&restricted_query, second_asset_id)
                .expect("position under rating filter"),
            Some(0)
        );
        assert_eq!(
            repository
                .query_asset_position(&restricted_query, first_asset_id)
                .expect("position of filtered-out asset"),
            None
        );
    }

    #[test]
    fn asset_neighbor_uses_full_query_and_stable_browse_order() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (_, first_asset_id) = seed_classifiable_asset(&repository, "neighbor-first");
        let (_, second_asset_id) = seed_classifiable_asset(&repository, "neighbor-second");
        let query = AssetQuery {
            version: ASSET_QUERY_VERSION,
            root: AssetQueryRoot::All,
            include_descendants: true,
            filter: AssetFilter::default(),
            sort: AssetSortField::FileName,
            sort_color: None,
            direction: SortDirection::Asc,
            page: 80,
            page_size: 1,
        };

        let next = repository
            .query_asset_neighbor(&query, first_asset_id, AssetNeighborDirection::Next)
            .expect("query next neighbor")
            .expect("next asset exists");
        assert_eq!(next.id, second_asset_id);
        let previous = repository
            .query_asset_neighbor(&query, second_asset_id, AssetNeighborDirection::Previous)
            .expect("query previous neighbor")
            .expect("previous asset exists");
        assert_eq!(previous.id, first_asset_id);
        assert!(
            repository
                .query_asset_neighbor(&query, first_asset_id, AssetNeighborDirection::Previous)
                .expect("query first boundary")
                .is_none()
        );
        assert!(
            repository
                .query_asset_neighbor(&query, second_asset_id, AssetNeighborDirection::Next)
                .expect("query last boundary")
                .is_none()
        );
    }

    #[test]
    fn extended_filters_share_query_scope_and_handle_missing_values() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (_, landscape) = seed_classifiable_asset(&repository, "extended-landscape");
        let (_, portrait) = seed_classifiable_asset(&repository, "extended-portrait");
        let (_, square) = seed_classifiable_asset(&repository, "extended-square");
        let (_, missing) = seed_classifiable_asset(&repository, "extended-missing");
        let connection = repository.open().expect("open database");
        for (id, width, height, extension, rating, color, time) in [
            (
                landscape,
                Some(3000),
                Some(2000),
                "jpeg",
                4,
                None,
                Some("2026-12-01T23:30:00"),
            ),
            (
                portrait,
                Some(2000),
                Some(3000),
                "png",
                2,
                Some("blue"),
                Some("2026-12-01T01:00:00"),
            ),
            (
                square,
                Some(1000),
                Some(1000),
                "webp",
                0,
                None,
                Some("2026-12-01T12:00:00"),
            ),
            (missing, None, None, "jpg", 1, None, None),
        ] {
            connection.execute("UPDATE assets SET width=?1,height=?2,extension=?3,rating=?4,color_label=?5,capture_time=?6 WHERE id=?7",
                params![width, height, extension, rating, color, time, id]).expect("seed extended fields");
        }
        let query = |filter| capture_query(AssetQueryRoot::All, filter);
        let ids = |filter| {
            repository
                .query_matching_asset_ids(&query(filter))
                .expect("matching IDs")
        };
        assert_eq!(
            ids(AssetFilter {
                excluded_auxiliary_tags: vec!["cat".into()],
                ..AssetFilter::default()
            }),
            vec![landscape, portrait, square, missing]
        );
        assert_eq!(
            ids(AssetFilter {
                aspect_ratios: vec!["3:2".into()],
                ..AssetFilter::default()
            }),
            vec![landscape, portrait]
        );
        assert_eq!(
            ids(AssetFilter {
                orientations: vec!["square".into()],
                ..AssetFilter::default()
            }),
            vec![square]
        );
        assert_eq!(
            ids(AssetFilter {
                formats: vec!["jpg".into()],
                ..AssetFilter::default()
            }),
            vec![landscape, missing]
        );
        assert_eq!(
            ids(AssetFilter {
                min_long_edge: Some(2500),
                max_long_edge: Some(3500),
                ..AssetFilter::default()
            }),
            vec![landscape, portrait]
        );
        assert_eq!(
            ids(AssetFilter {
                ratings: vec![0],
                rating_comparison: RatingComparison::Eq,
                ..AssetFilter::default()
            }),
            vec![square]
        );
        assert_eq!(
            ids(AssetFilter {
                ratings: vec![2],
                rating_comparison: RatingComparison::Lte,
                ..AssetFilter::default()
            }),
            vec![portrait, square, missing]
        );
        assert_eq!(
            ids(AssetFilter {
                unlabeled_only: true,
                ..AssetFilter::default()
            }),
            vec![landscape, square, missing]
        );
        assert_eq!(
            ids(AssetFilter {
                captured_time_from: Some("22:00".into()),
                captured_time_to: Some("02:00".into()),
                ..AssetFilter::default()
            }),
            vec![landscape, portrait]
        );
        connection
            .execute(
                "INSERT INTO collections(name,created_at,updated_at) VALUES('parent',?1,?1)",
                [now()],
            )
            .expect("parent");
        let parent = connection.last_insert_rowid();
        connection.execute("INSERT INTO collections(name,created_at,updated_at,parent_collection_id) VALUES('child',?1,?1,?2)", params![now(),parent]).expect("child");
        let child = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO collection_assets(collection_id,asset_id,added_at) VALUES(?1,?2,?3)",
                params![child, landscape, now()],
            )
            .expect("membership");
        assert_eq!(
            ids(AssetFilter {
                excluded_collection_id: Some(parent),
                ..AssetFilter::default()
            }),
            vec![portrait, square, missing]
        );
        assert!(
            repository
                .query_matching_asset_ids(&query(AssetFilter {
                    unlabeled_only: true,
                    color_labels: vec!["blue".into()],
                    ..AssetFilter::default()
                }))
                .is_err()
        );
        assert!(
            repository
                .query_matching_asset_ids(&query(AssetFilter {
                    captured_time_from: Some("25:00".into()),
                    ..AssetFilter::default()
                }))
                .is_err()
        );
    }

    #[test]
    fn batch_rating_is_atomic_and_clamps_each_asset_once() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (_, first) = seed_classifiable_asset(&repository, "batch-one");
        let (_, second) = seed_classifiable_asset(&repository, "batch-two");
        repository
            .update_asset_rating(first, 4)
            .expect("seed rating");
        repository
            .update_asset_rating(second, 1)
            .expect("seed rating");
        let delta = BatchRatingChange {
            rating: None,
            delta: Some(2),
        };
        for invalid_delta in [0, -6, 6] {
            assert!(
                repository
                    .apply_batch_rating(
                        &[first],
                        BatchRatingChange {
                            rating: None,
                            delta: Some(invalid_delta),
                        }
                    )
                    .is_err()
            );
        }
        repository
            .apply_batch_rating(&[first, second, first], delta)
            .expect("batch delta");
        assert_eq!(
            repository
                .get_asset_detail(first)
                .expect("first")
                .asset
                .rating,
            5
        );
        assert_eq!(
            repository
                .get_asset_detail(second)
                .expect("second")
                .asset
                .rating,
            3
        );
        assert!(
            repository
                .apply_batch_rating(&[second, i64::MAX], delta)
                .is_err()
        );
        assert_eq!(
            repository
                .get_asset_detail(second)
                .expect("rolled back")
                .asset
                .rating,
            3
        );
        assert!(
            repository
                .apply_batch_rating(
                    &[first],
                    BatchRatingChange {
                        rating: Some(6),
                        delta: None
                    }
                )
                .is_err()
        );
        assert!(
            repository
                .apply_batch_rating(
                    &[first],
                    BatchRatingChange {
                        rating: Some(2),
                        delta: Some(1)
                    }
                )
                .is_err()
        );
        repository
            .apply_batch_rating(
                &[first, second],
                BatchRatingChange {
                    rating: Some(0),
                    delta: None,
                },
            )
            .expect("set ratings");
        assert_eq!(
            repository
                .get_asset_detail(first)
                .expect("first")
                .asset
                .rating,
            0
        );
        assert_eq!(
            repository
                .get_asset_detail(second)
                .expect("second")
                .asset
                .rating,
            0
        );
    }

    #[test]
    fn manual_overrides_resolve_filter_restore_and_survive_auto_failure() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, asset_id) = seed_classifiable_asset(&repository, "one");
        let (_, second_asset_id) = seed_classifiable_asset(&repository, "two");

        let detail = repository
            .get_asset_detail(asset_id)
            .expect("initial detail");
        assert_eq!(detail.asset.rating, 0);
        assert_eq!(detail.asset.color_label, None);
        let marked = repository
            .update_asset_rating(asset_id, 4)
            .expect("rating update");
        assert_eq!(marked.asset.rating, 4);
        let marked = repository
            .update_asset_color_label(asset_id, Some("purple"))
            .expect("color label update");
        assert_eq!(marked.asset.color_label.as_deref(), Some("purple"));
        assert!(repository.update_asset_rating(asset_id, 6).is_err());
        assert!(
            repository
                .update_asset_color_label(asset_id, Some("orange"))
                .is_err()
        );
        let high_rated_path = "C:\\fixtures\\classification-one\\high-rated.jpg";
        let connection = repository
            .open()
            .expect("open database for rating threshold");
        connection
            .execute(
                "INSERT INTO assets(
                    library_id, asset_identity_key, absolute_path, relative_path, file_name,
                    extension, file_size, modified_at, fingerprint, width, height, orientation,
                    file_status, scan_status, analysis_status, first_seen_at, last_seen_at,
                    last_seen_scan, rating
                 ) VALUES(?1, ?2, ?3, 'high-rated.jpg', 'high-rated.jpg', 'jpg', 100, 1,
                          'fingerprint-high-rated', 1000, 800, 1, 'present', 'indexed',
                          'completed', 1, 1, 1, 5)",
                params![
                    library_id,
                    identity_key(Path::new(high_rated_path)),
                    high_rated_path
                ],
            )
            .expect("insert high-rated asset");
        let threshold_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                100,
                &AssetFilter {
                    ratings: vec![4],
                    ..AssetFilter::default()
                },
            )
            .expect("rating threshold filter");
        assert_eq!(threshold_filter.total, 2);
        let marked_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                100,
                &AssetFilter {
                    ratings: vec![4],
                    color_labels: vec!["purple".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("manual mark filter");
        assert_eq!(marked_filter.total, 1);
        assert_eq!(
            detail.asset.classification.primary_category.auto.as_deref(),
            Some("photo_landscape")
        );
        assert_eq!(
            detail
                .asset
                .classification
                .primary_category
                .effective
                .as_deref(),
            Some("photo_landscape")
        );
        assert_eq!(
            detail.asset.classification.auxiliary_tags.effective,
            Vec::<String>::new()
        );
        assert_eq!(
            detail.asset.classification.dominant_color_categories.auto,
            Some(vec!["blue".to_owned()])
        );
        let auto_palette_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                100,
                &AssetFilter {
                    color_categories: vec!["red".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("automatic palette filter");
        assert_eq!(auto_palette_filter.total, 0);

        let detail = repository
            .update_classification_override(
                asset_id,
                FIELD_PRIMARY_CATEGORY,
                Some(serde_json::json!("photo_other")),
            )
            .expect("other primary override");
        assert_eq!(
            detail
                .asset
                .classification
                .primary_category
                .manual
                .as_deref(),
            Some("photo_other")
        );
        assert_eq!(
            detail
                .asset
                .classification
                .primary_category
                .effective
                .as_deref(),
            Some("photo_other")
        );

        let _detail = repository
            .update_tag_override(asset_id, "favorite", Some("add"))
            .expect("tag add");
        let detail = repository
            .update_tag_override(asset_id, "outdoor", Some("remove"))
            .expect("tag remove");
        assert_eq!(
            detail.asset.classification.auxiliary_tags.effective,
            vec!["favorite"]
        );

        let detail = repository
            .update_classification_override(
                asset_id,
                FIELD_DOMINANT_COLOR_CATEGORY,
                Some(serde_json::json!(["orange", "blue"])),
            )
            .expect("palette override");
        assert_eq!(
            detail
                .asset
                .classification
                .dominant_color_categories
                .effective,
            Some(vec!["orange".to_owned(), "blue".to_owned()])
        );

        let filtered = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                100,
                &AssetFilter {
                    primary_categories: vec!["photo_other".into()],
                    auxiliary_tags: vec!["favorite".into()],
                    color_categories: vec!["orange".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("effective filter");
        assert_eq!(filtered.total, 1);
        assert_eq!(filtered.items[0].tone_label.as_deref(), Some("mid_tone"));
        assert_eq!(
            filtered.items[0].dominant_color_category.as_deref(),
            Some("orange")
        );

        let connection = repository.open().expect("open database");
        connection
            .execute(
                "UPDATE assets SET fingerprint='changed', semantic_status='failed' WHERE id=?1",
                [asset_id],
            )
            .expect("fail auto analysis");
        let failed_detail = repository
            .get_asset_detail(asset_id)
            .expect("failed detail");
        assert_eq!(failed_detail.asset.semantic_status, "failed");
        assert_eq!(
            failed_detail
                .asset
                .classification
                .primary_category
                .effective
                .as_deref(),
            Some("photo_other")
        );

        let restored = repository
            .restore_auto_classification(asset_id, None)
            .expect("restore all");
        assert_eq!(
            restored.asset.classification.primary_category.effective,
            None
        );
        assert!(
            restored
                .asset
                .classification
                .auxiliary_tags
                .effective
                .is_empty()
        );

        assert_eq!(
            repository
                .batch_update_classification(
                    &[asset_id, second_asset_id],
                    FIELD_PRIMARY_CATEGORY,
                    serde_json::json!("photo_still_life"),
                )
                .expect("batch primary override"),
            2
        );
        assert_eq!(
            repository
                .get_asset_detail(second_asset_id)
                .expect("second detail")
                .asset
                .classification
                .primary_category
                .effective
                .as_deref(),
            Some("photo_still_life")
        );
    }

    #[test]
    fn compatible_v6_label_only_history_projects_active_and_retired_topics_consistently() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, _) = repository
            .begin_scan("C:\\fixtures\\topic-projection", "topic-projection")
            .expect("begin projection fixture library");
        let connection = repository.open().expect("open projection fixture");
        let active_id = insert_topic_projection_asset(
            &connection,
            library_id,
            "active.jpg",
            "topic-projection-active",
            "completed",
        );
        let retired_id = insert_topic_projection_asset(
            &connection,
            library_id,
            "retired.jpg",
            "topic-projection-retired",
            "completed",
        );
        insert_topic_projection_primary_label(
            &connection,
            active_id,
            "photo_landscape",
            SIGLIP2_LEGACY_ANALYSIS_VERSION_V6,
            SIGLIP2_LEGACY_TAXONOMY_VERSION_V6,
            "topic-projection-active",
            false,
        );
        insert_topic_projection_primary_label(
            &connection,
            retired_id,
            "photo_architecture",
            SIGLIP2_LEGACY_ANALYSIS_VERSION_V6,
            SIGLIP2_LEGACY_TAXONOMY_VERSION_V6,
            "topic-projection-retired",
            false,
        );
        connection
            .execute(
                "UPDATE libraries SET status='ready' WHERE id=?1",
                [library_id],
            )
            .expect("finish fixture library");
        drop(connection);

        let active = repository
            .get_asset_detail(active_id)
            .expect("read active v6 history");
        assert_eq!(
            active.asset.classification.primary_category.auto.as_deref(),
            Some("photo_landscape")
        );
        assert_eq!(
            active
                .asset
                .semantic_labels
                .iter()
                .find(|label| label.is_primary)
                .map(|label| label.analysis_version.as_str()),
            Some(SIGLIP2_LEGACY_ANALYSIS_VERSION_V6)
        );
        assert_eq!(
            active
                .asset
                .semantic_labels
                .iter()
                .find(|label| label.is_primary)
                .map(|label| label.taxonomy_version.as_str()),
            Some(SIGLIP2_LEGACY_TAXONOMY_VERSION_V6)
        );

        let retired = repository
            .get_asset_detail(retired_id)
            .expect("read retired v6 history");
        assert_eq!(
            retired
                .asset
                .classification
                .primary_category
                .auto
                .as_deref(),
            Some("photo_other")
        );
        assert!(
            retired
                .asset
                .semantic_labels
                .iter()
                .any(|label| label.label_id == "photo_architecture")
        );
        assert!(
            !retired
                .asset
                .semantic_labels
                .iter()
                .any(|label| label.label_id == "photo_other")
        );

        let landscape_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    primary_categories: vec!["photo_landscape".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("filter active v6 primary");
        assert_eq!(landscape_filter.total, 1);
        let other_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    primary_categories: vec!["photo_other".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("filter retired v6 primary projection");
        assert_eq!(other_filter.total, 1);
        let retired_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    primary_categories: vec!["photo_architecture".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("retired category filter has no independent result");
        assert_eq!(retired_filter.total, 0);

        let groups = repository
            .list_semantic_groups(library_id)
            .expect("list projected semantic groups");
        assert!(
            groups
                .iter()
                .any(|group| group.label_id == "photo_other" && group.asset_count == 1)
        );
        assert!(
            groups
                .iter()
                .any(|group| group.label_id == "photo_landscape" && group.asset_count == 1)
        );

        let query = AssetQuery {
            version: ASSET_QUERY_VERSION,
            root: AssetQueryRoot::All,
            include_descendants: true,
            filter: AssetFilter::default(),
            sort: AssetSortField::FileName,
            sort_color: None,
            direction: SortDirection::Asc,
            page: 1,
            page_size: 20,
        };
        let category_groups = repository
            .query_asset_groups(&query, AssetGroupBy::PrimaryCategory, 1, 20)
            .expect("group projected primary categories");
        assert_eq!(category_groups.global_unique_total, 2);
        assert_eq!(category_groups.group_count, 2);
        assert!(
            category_groups
                .groups
                .iter()
                .any(|group| group.key == "photo_other" && group.unique_count == 1)
        );

        let export_source = repository
            .list_assets_for_organization(
                library_id,
                &AssetFilter {
                    primary_categories: vec!["photo_other".into()],
                    ..AssetFilter::default()
                },
                None,
            )
            .expect("list organization/export source assets");
        assert_eq!(export_source.len(), 1);
        assert_eq!(
            export_source[0]
                .classification
                .primary_category
                .effective
                .as_deref(),
            Some("photo_other")
        );
    }

    #[test]
    fn fallback_requires_completed_compatible_topic_results_and_other_is_manual_anytime() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, _) = repository
            .begin_scan("C:\\fixtures\\fallback-state", "fallback-state")
            .expect("begin fallback fixture library");
        let connection = repository.open().expect("open fallback fixture");
        let asset_id = insert_topic_projection_asset(
            &connection,
            library_id,
            "fallback.jpg",
            "fallback-current-fingerprint",
            "not_analyzed",
        );
        insert_topic_projection_evidence(
            &connection,
            asset_id,
            SIGLIP2_ANALYSIS_VERSION,
            TAXONOMY_VERSION,
            "fallback-current-fingerprint",
            "photo_architecture",
        );
        connection
            .execute(
                "UPDATE libraries SET status='ready' WHERE id=?1",
                [library_id],
            )
            .expect("finish fallback fixture library");
        drop(connection);

        for status in ["not_analyzed", "queued", "running", "failed"] {
            repository
                .open()
                .expect("open status updater")
                .execute(
                    "UPDATE assets SET semantic_status=?1 WHERE id=?2",
                    params![status, asset_id],
                )
                .expect("update semantic status");
            let detail = repository
                .get_asset_detail(asset_id)
                .expect("read noncompleted status");
            assert_eq!(detail.asset.semantic_status, status);
            assert_eq!(detail.asset.classification.primary_category.auto, None);
            assert_eq!(detail.asset.classification.primary_category.effective, None);
        }

        repository
            .open()
            .expect("open completed status updater")
            .execute(
                "UPDATE assets SET semantic_status='completed' WHERE id=?1",
                [asset_id],
            )
            .expect("mark completed");
        let completed = repository
            .get_asset_detail(asset_id)
            .expect("read completed fallback");
        assert_eq!(
            completed
                .asset
                .classification
                .primary_category
                .auto
                .as_deref(),
            Some("photo_other")
        );

        let connection = repository.open().expect("open disabled-profile fixture");
        connection
            .execute(
                "INSERT INTO semantic_models(
                    name, version, analysis_version, license, source_url, model_sha256,
                    tokenizer_sha256, model_path, tokenizer_path, execution_backend,
                    installed_at, is_active
                 ) VALUES(?1, ?2, ?3, 'Apache-2.0', 'fixture', 'hash', 'hash',
                          'fixture-model', 'fixture-tokenizer', 'cpu', ?4, 1)",
                params![
                    crate::semantic::SIGLIP2_SO400M14_384_MODEL_NAME,
                    crate::semantic::SIGLIP2_SO400M14_384_MODEL_VERSION,
                    crate::semantic::SIGLIP2_SO400M14_384_ANALYSIS_VERSION,
                    now(),
                ],
            )
            .expect("set profile with primary labels disabled");
        drop(connection);
        let disabled = repository
            .get_asset_detail(asset_id)
            .expect("read disabled topic profile");
        assert_eq!(disabled.asset.classification.primary_category.auto, None);
        assert_eq!(
            disabled.asset.classification.primary_category.effective,
            None
        );

        repository
            .open()
            .expect("open failed state updater")
            .execute(
                "UPDATE assets SET semantic_status='failed' WHERE id=?1",
                [asset_id],
            )
            .expect("mark disabled analysis failed");
        let manual_other = repository
            .update_classification_override(
                asset_id,
                FIELD_PRIMARY_CATEGORY,
                Some(serde_json::json!("photo_other")),
            )
            .expect("manual other remains valid while automatic analysis is unavailable");
        assert_eq!(
            manual_other.asset.classification.primary_category.auto,
            None
        );
        assert_eq!(
            manual_other
                .asset
                .classification
                .primary_category
                .effective
                .as_deref(),
            Some("photo_other")
        );
        assert_eq!(
            manual_other.asset.classification.primary_category.source,
            crate::classification::ClassificationSource::Manual
        );
    }

    #[test]
    fn historical_manual_retired_category_keeps_raw_id_and_projects_effective_other() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, asset_id) =
            seed_classifiable_asset(&repository, "manual-retired-projection");
        let connection = repository.open().expect("open manual projection fixture");
        connection
            .execute(
                "INSERT INTO manual_classification_overrides(
                    asset_id, field, value_json, updated_at
                 ) VALUES(?1, ?2, ?3, ?4)",
                params![
                    asset_id,
                    FIELD_PRIMARY_CATEGORY,
                    serde_json::json!("photo_abstract").to_string(),
                    now(),
                ],
            )
            .expect("insert historic retired manual primary");
        drop(connection);

        let detail = repository
            .get_asset_detail(asset_id)
            .expect("read historic manual primary");
        assert_eq!(
            detail.asset.classification.primary_category.auto.as_deref(),
            Some("photo_landscape")
        );
        assert_eq!(
            detail
                .asset
                .classification
                .primary_category
                .manual
                .as_deref(),
            Some("photo_abstract")
        );
        assert_eq!(
            detail
                .asset
                .classification
                .primary_category
                .effective
                .as_deref(),
            Some("photo_other")
        );
        assert_eq!(
            detail.asset.classification.primary_category.source,
            crate::classification::ClassificationSource::Manual
        );
        assert!(
            repository
                .update_classification_override(
                    asset_id,
                    FIELD_PRIMARY_CATEGORY,
                    Some(serde_json::json!("photo_macro")),
                )
                .is_err()
        );

        let other_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    primary_categories: vec!["photo_other".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("filter retired manual as other");
        assert_eq!(other_filter.total, 1);
        let abstract_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    primary_categories: vec!["photo_abstract".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("retired manual filter is empty");
        assert_eq!(abstract_filter.total, 0);
        let groups = repository
            .list_semantic_groups(library_id)
            .expect("list manual primary group");
        assert!(
            groups
                .iter()
                .any(|group| group.label_id == "photo_other" && group.asset_count == 1)
        );
    }

    #[test]
    fn completed_without_active_primary_projects_other_from_compatible_evidence() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, asset_id) = seed_classifiable_asset(&repository, "unknown");
        let connection = repository.open().expect("open database");
        let empty_embedding_id = insert_topic_projection_asset(
            &connection,
            library_id,
            "empty-embedding.jpg",
            "fingerprint-empty-embedding",
            "completed",
        );
        let stale_fingerprint_id = insert_topic_projection_asset(
            &connection,
            library_id,
            "stale-fingerprint.jpg",
            "fingerprint-current-stale-fixture",
            "completed",
        );
        connection
            .execute("DELETE FROM semantic_labels WHERE asset_id=?1", [asset_id])
            .expect("remove current labels");
        connection
            .execute(
                "UPDATE assets SET semantic_status='completed', semantic_error=NULL WHERE id=?1",
                [asset_id],
            )
            .expect("mark empty semantic analysis complete");
        connection
            .execute(
                "INSERT INTO semantic_labels(
                    asset_id, label, display_name, similarity, threshold, model_name,
                    model_version, analysis_version, taxonomy_version, category_group,
                    generated_at, source_fingerprint, is_primary, is_manual
                 ) VALUES(?1, 'landscape', '旧风景', 0.95, 0.16, ?2, ?3, ?4, 'legacy-v1',
                          'scene', ?5, 'fingerprint-unknown', 1, 0)",
                params![
                    asset_id,
                    MODEL_NAME,
                    MODEL_VERSION,
                    SEMANTIC_ANALYSIS_VERSION,
                    now()
                ],
            )
            .expect("seed stale taxonomy label");
        let valid_embedding = vec![0.25_f32.to_le_bytes(); 768].concat();
        insert_topic_projection_embedding(
            &connection,
            asset_id,
            SIGLIP2_ANALYSIS_VERSION,
            TAXONOMY_VERSION,
            "fingerprint-unknown",
            768,
            &valid_embedding,
        );
        insert_topic_projection_embedding(
            &connection,
            empty_embedding_id,
            SIGLIP2_ANALYSIS_VERSION,
            TAXONOMY_VERSION,
            "fingerprint-empty-embedding",
            0,
            &[],
        );
        insert_topic_projection_embedding(
            &connection,
            stale_fingerprint_id,
            SIGLIP2_ANALYSIS_VERSION,
            TAXONOMY_VERSION,
            "stale-source-fingerprint",
            768,
            &valid_embedding,
        );
        let detail = repository
            .get_asset_detail(asset_id)
            .expect("load other-projected detail");
        assert!(detail.asset.semantic_labels.is_empty());
        assert_eq!(
            detail.asset.classification.primary_category.auto.as_deref(),
            Some("photo_other")
        );
        assert_eq!(
            detail
                .asset
                .classification
                .primary_category
                .effective
                .as_deref(),
            Some("photo_other")
        );

        for invalid_embedding_id in [empty_embedding_id, stale_fingerprint_id] {
            let invalid_detail = repository
                .get_asset_detail(invalid_embedding_id)
                .expect("load invalid embedding fixture");
            assert_eq!(
                invalid_detail.asset.classification.primary_category.auto,
                None
            );
            assert_eq!(
                invalid_detail
                    .asset
                    .classification
                    .primary_category
                    .effective,
                None
            );
        }

        let abstract_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                100,
                &AssetFilter {
                    primary_categories: vec!["photo_abstract".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("retired category filter is empty");
        assert_eq!(abstract_filter.total, 0);
        let other_filter = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                100,
                &AssetFilter {
                    primary_categories: vec!["photo_other".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("filter effective other category");
        assert_eq!(other_filter.total, 1);
        let groups = repository
            .list_semantic_groups(library_id)
            .expect("list semantic groups");
        assert!(
            !groups
                .iter()
                .any(|group| group.label_id == "photo_abstract")
        );
        assert!(
            groups
                .iter()
                .any(|group| group.label_id == "photo_other" && group.asset_count == 1)
        );

        let query = AssetQuery {
            version: ASSET_QUERY_VERSION,
            root: AssetQueryRoot::Source { library_id },
            include_descendants: true,
            filter: AssetFilter::default(),
            sort: AssetSortField::FileName,
            sort_color: None,
            direction: SortDirection::Asc,
            page: 1,
            page_size: 20,
        };
        let page = repository
            .query_assets(&query)
            .expect("query grid projection from current embedding");
        let grid_valid = page
            .items
            .iter()
            .find(|item| item.id == asset_id)
            .expect("valid embedding fixture in browse page");
        assert_eq!(
            grid_valid
                .classification
                .primary_category
                .effective
                .as_deref(),
            Some("photo_other")
        );
        for invalid_embedding_id in [empty_embedding_id, stale_fingerprint_id] {
            let grid_invalid = page
                .items
                .iter()
                .find(|item| item.id == invalid_embedding_id)
                .expect("invalid embedding fixture in browse page");
            assert_eq!(grid_invalid.classification.primary_category.effective, None);
        }
        let category_groups = repository
            .query_asset_groups(&query, AssetGroupBy::PrimaryCategory, 1, 20)
            .expect("group current embedding projection");
        assert!(
            category_groups
                .groups
                .iter()
                .any(|group| { group.key == "photo_other" && group.unique_count == 1 })
        );
    }

    #[test]
    fn organization_plan_uses_projected_other_and_keeps_pending_semantic_missing() {
        let temp = tempfile::tempdir().expect("temp dir");
        let source_root = temp.path().join("source");
        std::fs::create_dir(&source_root).expect("create fixture source root");
        let target_root = temp.path().join("organization-output");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, _) = repository
            .begin_scan(
                &source_root.to_string_lossy(),
                "organization-topic-projection",
            )
            .expect("begin organization projection fixture");
        let connection = repository.open().expect("open projection database");
        let other_id = insert_topic_projection_asset(
            &connection,
            library_id,
            "retired.jpg",
            "organization-retired-fingerprint",
            "completed",
        );
        let pending_id = insert_topic_projection_asset(
            &connection,
            library_id,
            "pending.jpg",
            "organization-pending-fingerprint",
            "pending",
        );
        for (asset_id, file_name) in [(other_id, "retired.jpg"), (pending_id, "pending.jpg")] {
            let path = source_root.join(file_name);
            std::fs::write(&path, b"test-owned image fixture").expect("write fixture file");
            connection
                .execute(
                    "UPDATE assets SET absolute_path=?1, asset_identity_key=?2 WHERE id=?3",
                    params![path.to_string_lossy(), identity_key(&path), asset_id,],
                )
                .expect("point fixture asset at test-owned file");
        }
        insert_topic_projection_primary_label(
            &connection,
            other_id,
            "photo_architecture",
            SIGLIP2_LEGACY_ANALYSIS_VERSION_V6,
            SIGLIP2_LEGACY_TAXONOMY_VERSION_V6,
            "organization-retired-fingerprint",
            false,
        );
        connection
            .execute(
                "UPDATE libraries SET status='ready' WHERE id=?1",
                [library_id],
            )
            .expect("finish organization projection fixture");
        drop(connection);

        let query = AssetQuery {
            version: ASSET_QUERY_VERSION,
            root: AssetQueryRoot::Source { library_id },
            include_descendants: false,
            filter: AssetFilter::default(),
            sort: AssetSortField::FileName,
            sort_color: None,
            direction: SortDirection::Asc,
            page: 1,
            page_size: 20,
        };
        let assets = repository
            .list_assets_for_query(&query)
            .expect("load projected organization assets");
        let other_asset = assets
            .iter()
            .find(|asset| asset.id == other_id)
            .expect("retired historical asset");
        assert_eq!(
            other_asset
                .classification
                .primary_category
                .effective
                .as_deref(),
            Some("photo_other")
        );
        let pending_asset = assets
            .iter()
            .find(|asset| asset.id == pending_id)
            .expect("pending asset");
        assert_eq!(
            pending_asset.classification.primary_category.effective,
            None
        );

        let request = crate::models::OrganizationPlanRequest {
            library_id,
            target_root: target_root.to_string_lossy().into_owned(),
            scope: crate::models::OrganizationScope::All,
            filter: AssetFilter::default(),
            selected_asset_ids: Vec::new(),
            rules: crate::models::OrganizationRules {
                levels: vec![crate::models::OrganizationLevel {
                    kind: crate::models::OrganizationLevelKind::PrimarySemantic,
                    fallback: crate::models::OrganizationMissingFallback::Block,
                }],
                template: "{original_stem}".into(),
                missing_fallback: crate::models::OrganizationMissingFallback::Block,
                ..crate::models::OrganizationRules::default()
            },
        };
        let plan =
            crate::organization::build_plan(&request, &source_root.to_string_lossy(), assets)
                .expect("build organization preview");
        let other_item = plan
            .items
            .iter()
            .find(|item| item.asset_id == other_id)
            .expect("projected other organization item");
        assert_eq!(other_item.target_relative_path, "photo_other/retired.jpg");
        assert_eq!(
            other_item.variables.get("semantic").map(String::as_str),
            Some("photo_other")
        );
        assert!(
            !other_item
                .issues
                .iter()
                .any(|issue| issue.code == "semantic_missing")
        );

        let pending_item = plan
            .items
            .iter()
            .find(|item| item.asset_id == pending_id)
            .expect("pending organization item");
        assert_eq!(pending_item.target_relative_path, "pending.jpg");
        assert_eq!(
            pending_item.variables.get("semantic").map(String::as_str),
            Some("")
        );
        assert!(
            pending_item
                .issues
                .iter()
                .any(|issue| issue.code == "semantic_missing")
        );
    }

    #[test]
    fn primary_filter_selects_highest_scored_canonical_topic() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, asset_id) = seed_classifiable_asset(&repository, "primary-filter-order");
        let connection = repository.open().expect("open database");
        connection
            .execute(
                "UPDATE semantic_labels SET similarity=0.80
                 WHERE asset_id=?1 AND label='landscape'",
                [asset_id],
            )
            .expect("lower landscape score");
        for (label, display_name, similarity) in [
            ("document", "Document", 0.99),
            ("photo_abstract", "Abstract", 0.70),
        ] {
            connection
                .execute(
                    "INSERT INTO semantic_labels(
                        asset_id, label, display_name, similarity, threshold, model_name,
                        model_version, analysis_version, taxonomy_version, category_group,
                        generated_at, source_fingerprint, is_primary, is_manual
                     ) VALUES(?1, ?2, ?3, ?4, 0.2, ?5, ?6, ?7, ?8, 'scene', ?9, ?10, 1, 0)",
                    params![
                        asset_id,
                        label,
                        display_name,
                        similarity,
                        SIGLIP2_MODEL_NAME,
                        SIGLIP2_MODEL_VERSION,
                        SIGLIP2_ANALYSIS_VERSION,
                        TAXONOMY_VERSION,
                        now(),
                        "fingerprint-primary-filter-order"
                    ],
                )
                .expect("insert current topic fixture label");
        }
        let stored_invalid_label: String = connection
            .query_row(
                "SELECT label FROM semantic_labels WHERE asset_id=?1 AND label='document'",
                [asset_id],
                |row| row.get(0),
            )
            .expect("invalid source label remains stored");
        assert_eq!(stored_invalid_label, "document");
        drop(connection);

        let detail = repository.get_asset_detail(asset_id).expect("asset detail");
        assert_eq!(
            detail
                .asset
                .classification
                .primary_category
                .effective
                .as_deref(),
            Some("photo_landscape")
        );
        assert!(
            detail
                .asset
                .semantic_labels
                .iter()
                .any(|label| label.label_id == "photo_abstract")
        );
        assert!(
            detail
                .asset
                .semantic_labels
                .iter()
                .all(|label| label.label_id != "document")
        );

        let landscape = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    primary_categories: vec!["photo_landscape".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("filter displayed landscape topic");
        assert_eq!(landscape.total, 1);
        assert_eq!(landscape.items[0].id, asset_id);
        let abstract_topic = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter {
                    primary_categories: vec!["photo_abstract".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("lower-scored valid topic is not effective primary");
        assert_eq!(abstract_topic.total, 0);
    }

    #[test]
    fn current_retired_primary_projects_other_without_its_own_filter_key() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, asset_id) = seed_classifiable_asset(&repository, "real-abstract");
        let connection = repository.open().expect("open database");
        connection
            .execute(
                "UPDATE semantic_labels
                 SET label='photo_abstract', display_name='抽象艺术'
                 WHERE asset_id=?1 AND is_primary=1",
                [asset_id],
            )
            .expect("seed real abstract prediction");
        drop(connection);

        let detail = repository
            .get_asset_detail(asset_id)
            .expect("load real abstract detail");
        assert_eq!(
            detail.asset.classification.primary_category.auto.as_deref(),
            Some("photo_other")
        );
        assert_eq!(
            detail
                .asset
                .classification
                .primary_category
                .effective
                .as_deref(),
            Some("photo_other")
        );
        let filtered = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                100,
                &AssetFilter {
                    primary_categories: vec!["photo_abstract".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("filter retired primary");
        assert_eq!(filtered.total, 0);
        let other = repository
            .list_assets(
                library_id,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                100,
                &AssetFilter {
                    primary_categories: vec!["photo_other".into()],
                    ..AssetFilter::default()
                },
            )
            .expect("filter projected other");
        assert_eq!(other.total, 1);
    }

    #[test]
    fn library_root_is_unique_and_survives_repository_restart() {
        let temp = tempfile::tempdir().expect("temp dir");
        let database = temp.path().join("database.sqlite3");
        let repository = Repository::new(&database);
        repository.initialize().expect("initialize");
        let (first_id, first_generation) = repository
            .begin_scan("C:\\synthetic 图库", "task-one")
            .expect("first scan");
        repository
            .cancel_scan("task-one", first_id)
            .expect("cancel first");
        let (second_id, second_generation) = repository
            .begin_scan("C:\\synthetic 图库", "task-two")
            .expect("second scan");
        repository
            .cancel_scan("task-two", second_id)
            .expect("cancel second");

        assert_eq!(first_id, second_id);
        assert_eq!(first_generation + 1, second_generation);

        let reopened = Repository::new(database);
        reopened.initialize().expect("reopen");
        let libraries = reopened.list_libraries().expect("libraries");
        assert_eq!(libraries.len(), 1);
        assert_eq!(libraries[0].root_path, "C:\\synthetic 图库");
    }

    #[test]
    fn manual_library_parent_is_persistent_and_cycles_are_rejected() {
        let temp = tempfile::tempdir().expect("temp dir");
        let database = temp.path().join("database.sqlite3");
        let repository = Repository::new(&database);
        repository.initialize().expect("initialize");

        let (a, _) = repository
            .begin_scan("C:\\photos\\A", "manual-a")
            .expect("library a");
        repository.cancel_scan("manual-a", a).expect("cancel a");
        let (b, _) = repository
            .begin_scan("D:\\exports\\B", "manual-b")
            .expect("library b");
        repository.cancel_scan("manual-b", b).expect("cancel b");
        let (c, _) = repository
            .begin_scan("E:\\selected\\C", "manual-c")
            .expect("library c");
        repository.cancel_scan("manual-c", c).expect("cancel c");

        assert!(
            repository
                .set_library_parent(b, Some(a))
                .expect("b under a")
        );
        assert!(
            repository
                .set_library_parent(c, Some(b))
                .expect("c under b")
        );
        assert!(matches!(
            repository.set_library_parent(a, Some(c)),
            Err(AppError::InvalidArgument(_))
        ));
        assert!(matches!(
            repository.set_library_parent(a, Some(a)),
            Err(AppError::InvalidArgument(_))
        ));

        let reopened = Repository::new(database);
        reopened.initialize().expect("reopen");
        let libraries = reopened.list_libraries().expect("libraries");
        assert_eq!(
            libraries
                .iter()
                .find(|library| library.id == b)
                .and_then(|library| library.parent_library_id),
            Some(a)
        );
        assert_eq!(
            libraries
                .iter()
                .find(|library| library.id == c)
                .and_then(|library| library.parent_library_id),
            Some(b)
        );

        reopened
            .set_library_parent(c, None)
            .expect("move c to root");
        let root_libraries = reopened.list_libraries().expect("root libraries");
        assert_eq!(
            root_libraries
                .iter()
                .find(|library| library.id == c)
                .and_then(|library| library.parent_library_id),
            None
        );
    }

    #[test]
    fn asset_library_assignment_is_virtual_and_survives_restore() {
        let temp = tempfile::tempdir().expect("temp dir");
        let database = temp.path().join("database.sqlite3");
        let repository = Repository::new(&database);
        repository.initialize().expect("initialize");

        let (source_library, source_generation) = repository
            .begin_scan("C:\\photos\\source", "asset-source-task")
            .expect("source library");
        repository
            .cancel_scan("asset-source-task", source_library)
            .expect("cancel source");
        let (target_library, _) = repository
            .begin_scan("D:\\photos\\target", "asset-target-task")
            .expect("target library");
        repository
            .cancel_scan("asset-target-task", target_library)
            .expect("cancel target");

        let snapshot = FileSnapshot {
            absolute_path: "C:\\photos\\source\\photo.jpg".into(),
            relative_path: "photo.jpg".into(),
            file_name: "photo.jpg".into(),
            extension: "jpg".into(),
            file_size: 42,
            modified_at: 100,
        };
        let asset_id = repository
            .upsert_failed_asset(
                source_library,
                source_generation,
                &snapshot,
                "fingerprint-source",
                "fixture failure",
            )
            .expect("asset");
        let before_source = repository.asset_source(asset_id).expect("source before");

        let source_assets = repository
            .list_assets(
                source_library,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter::default(),
            )
            .expect("source assets");
        assert_eq!(source_assets.total, 1);

        assert!(
            repository
                .assign_asset_to_library(asset_id, target_library)
                .expect("assign asset")
        );
        let target_assets = repository
            .list_assets(
                target_library,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter::default(),
            )
            .expect("target assets");
        assert_eq!(target_assets.total, 0);
        assert_eq!(
            repository.asset_source(asset_id).expect("source after"),
            before_source
        );

        assert!(
            repository
                .assign_asset_to_library(asset_id, source_library)
                .expect("restore automatic assignment")
        );
        let restored_target_assets = repository
            .list_assets(
                target_library,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter::default(),
            )
            .expect("restored target assets");
        assert_eq!(restored_target_assets.total, 0);
        let restored_source_assets = repository
            .list_assets(
                source_library,
                AssetSortField::FileName,
                SortDirection::Asc,
                1,
                20,
                &AssetFilter::default(),
            )
            .expect("restored source assets");
        assert_eq!(restored_source_assets.total, 1);
    }

    #[test]
    fn unfiltered_asset_count_plan_avoids_feature_table_joins() {
        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let query = legacy_asset_query(
            1,
            AssetSortField::FileName,
            SortDirection::Asc,
            1,
            100,
            &AssetFilter::default(),
        );
        let (where_sql, values) = asset_filter_sql(&query);
        let count_sql = asset_count_sql(&where_sql, &query.filter);
        assert!(!count_sql.contains("tone_features"));
        assert!(!count_sql.contains("color_features"));

        let connection = repository.open().expect("open database");
        let mut statement = connection
            .prepare(&format!("EXPLAIN QUERY PLAN {count_sql}"))
            .expect("prepare count plan");
        let details = statement
            .query_map(params_from_iter(values.iter()), |row| {
                row.get::<_, String>(3)
            })
            .expect("query count plan")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect count plan");
        assert!(details.iter().any(|detail| detail.contains("assets")));
        assert!(details.iter().all(|detail| {
            !detail.contains("tone_features") && !detail.contains("color_features")
        }));

        let tone_filter = AssetFilter {
            tone_labels: vec!["mid_tone".into()],
            ..AssetFilter::default()
        };
        let tone_query = legacy_asset_query(
            1,
            AssetSortField::FileName,
            SortDirection::Asc,
            1,
            100,
            &tone_filter,
        );
        let (tone_where_sql, _) = asset_filter_sql(&tone_query);
        let tone_count_sql = asset_count_sql(&tone_where_sql, &tone_query.filter);
        assert!(tone_count_sql.contains("LEFT JOIN tone_features tf"));
        assert!(!tone_count_sql.contains("color_features"));
    }

    #[test]
    fn removing_large_unicode_library_batches_assets_and_preserves_original_files() {
        let temp = tempfile::tempdir().expect("temp dir");
        let source = temp.path().join("大型图库 😀");
        std::fs::create_dir_all(&source).expect("create source fixture");
        let original = source.join("原图-0599.jpg");
        std::fs::write(&original, b"original fixture bytes").expect("write source fixture");
        let original_bytes = std::fs::read(&original).expect("read source fixture");

        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, generation) = repository
            .begin_scan(&source.to_string_lossy(), "large-unicode-remove")
            .expect("begin scan");
        repository
            .cancel_scan("large-unicode-remove", library_id)
            .expect("cancel fixture scan");

        let mut connection = repository.open().expect("open database");
        let transaction = connection.transaction().expect("begin seed transaction");
        {
            let mut insert = transaction
                .prepare(
                    "INSERT INTO assets(
                        library_id, asset_identity_key, absolute_path, relative_path,
                        file_name, extension, file_size, modified_at, fingerprint,
                        file_status, scan_status, analysis_status, first_seen_at,
                        last_seen_at, last_seen_scan
                     ) VALUES(?1, ?2, ?3, ?4, ?5, 'jpg', 100, 1, ?6,
                              'present', 'indexed', 'completed',
                              '2026-09-01T00:00:00Z', '2026-09-01T00:00:00Z', ?7)",
                )
                .expect("prepare asset fixture");
            for index in 0..600 {
                let file_name = format!("原图-{index:04}.jpg");
                let absolute_path = source.join(&file_name);
                insert
                    .execute(params![
                        library_id,
                        identity_key(&absolute_path),
                        absolute_path.to_string_lossy(),
                        file_name,
                        format!("IMG_{index:04}.jpg"),
                        format!("fixture-fingerprint-{index:04}"),
                        generation
                    ])
                    .expect("insert asset fixture");
            }
        }
        transaction.commit().expect("commit seed transaction");
        drop(connection);

        let result = repository
            .remove_library_with_reconciliation(library_id)
            .expect("remove large fixture library");
        assert!(result.removed);
        assert_eq!(result.removed_preview_asset_ids.len(), 600);
        assert!(
            result
                .removed_preview_asset_ids
                .windows(2)
                .all(|pair| pair[0] < pair[1])
        );
        assert!(result.removed_thumbnail_cache_paths.is_empty());
        assert_eq!(
            std::fs::read(&original).expect("original remains"),
            original_bytes
        );
        assert!(
            repository
                .list_libraries()
                .expect("list libraries")
                .is_empty()
        );
    }

    #[test]
    fn removing_library_clears_index_but_not_source_directory() {
        let temp = tempfile::tempdir().expect("temp dir");
        let source = temp.path().join("图库 😀");
        std::fs::create_dir_all(&source).expect("source dir");
        let image = source.join("原图.png");
        std::fs::write(&image, b"fixture source bytes").expect("source file");
        let before = std::fs::read(&image).expect("read source");

        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, _) = repository
            .begin_scan(&source.to_string_lossy(), "remove-library-task")
            .expect("begin scan");
        repository
            .cancel_scan("remove-library-task", library_id)
            .expect("cancel scan");

        assert!(repository.remove_library(library_id).expect("remove index"));
        assert!(source.is_dir());
        assert_eq!(std::fs::read(&image).expect("source after"), before);
        assert!(repository.list_libraries().expect("libraries").is_empty());
    }

    struct CaptureMetadataFixture<'a> {
        camera_make: Option<&'a str>,
        camera_model: Option<&'a str>,
        lens_model: Option<&'a str>,
        exposure_time: Option<&'a str>,
        aperture: Option<f64>,
        iso: Option<i64>,
        focal_length: Option<f64>,
    }

    fn insert_capture_metadata_fixture(
        repository: &Repository,
        library_id: i64,
        suffix: &str,
        metadata: CaptureMetadataFixture<'_>,
    ) -> i64 {
        let absolute_path = format!(r"C:\fixtures\capture-metadata\{suffix}.jpg");
        let timestamp = now();
        let connection = repository.open().expect("open capture fixture database");
        connection
            .execute(
                "INSERT INTO assets(
                    library_id, asset_identity_key, absolute_path, relative_path, file_name,
                    extension, file_size, modified_at, fingerprint, camera_make, camera_model,
                    lens_model, exposure_time, aperture, iso, focal_length, file_status,
                    scan_status, analysis_status, semantic_status, first_seen_at, last_seen_at
                 ) VALUES(?1, ?2, ?3, ?4, ?4, 'jpg', 100, 1, ?5, ?6, ?7, ?8, ?9, ?10, ?11,
                          ?12, 'present', 'indexed', 'completed', 'completed', ?13, ?13)",
                params![
                    library_id,
                    format!("capture-metadata-{library_id}-{suffix}"),
                    absolute_path,
                    format!("{suffix}.jpg"),
                    format!("capture-metadata-fingerprint-{library_id}-{suffix}"),
                    metadata.camera_make,
                    metadata.camera_model,
                    metadata.lens_model,
                    metadata.exposure_time,
                    metadata.aperture,
                    metadata.iso,
                    metadata.focal_length,
                    timestamp,
                ],
            )
            .expect("insert capture metadata fixture");
        connection.last_insert_rowid()
    }

    fn capture_query(root: AssetQueryRoot, filter: AssetFilter) -> AssetQuery {
        AssetQuery {
            version: ASSET_QUERY_VERSION,
            root,
            include_descendants: false,
            filter,
            sort: AssetSortField::FileName,
            sort_color: None,
            direction: SortDirection::Asc,
            page: 1,
            page_size: 1,
        }
    }

    #[test]
    fn asset_sorting_is_numeric_stable_paged_and_shared_by_groups_neighbors_and_export() {
        struct SortFixture {
            suffix: &'static str,
            name: &'static str,
            capture_time: Option<&'static str>,
            modified_at: i64,
            focal_length: Option<f64>,
            aperture: Option<f64>,
            iso: Option<i64>,
            brightness: Option<f64>,
            contrast: Option<f64>,
            saturation: Option<f64>,
            rating: i64,
            dominant_color_category: Option<&'static str>,
            palette_json: Option<String>,
        }

        fn names_for_query(repository: &Repository, query: &AssetQuery) -> Vec<String> {
            let mut query = query.clone();
            query.page = 1;
            query.page_size = 20;
            repository
                .query_assets(&query)
                .expect("query sorted assets")
                .items
                .into_iter()
                .map(|asset| asset.file_name)
                .collect()
        }

        fn assert_order(
            repository: &Repository,
            query: &AssetQuery,
            sort: AssetSortField,
            direction: SortDirection,
            expected: &[&str],
        ) {
            let page = AssetQuery {
                sort,
                direction,
                page: 1,
                page_size: 20,
                ..query.clone()
            };
            let actual = names_for_query(repository, &page);
            assert_eq!(
                actual.iter().map(String::as_str).collect::<Vec<_>>(),
                expected,
                "sort={sort:?}, direction={direction:?}"
            );
        }

        let temp = tempfile::tempdir().expect("temp dir");
        let repository = Repository::new(temp.path().join("asset-sort.sqlite3"));
        repository.initialize().expect("initialize database");
        let red_mixed = serde_json::json!({
            "coveragePalette": [
                {"rank": 1, "color": "#CC3333", "category": "ReD", "areaCoverage": 0.2},
                {"rank": 2, "color": "#990000", "category": "red", "areaCoverage": 0.3},
                {"rank": 3, "color": "#FF0000", "category": "red", "areaCoverage": 0.7}
            ],
            "prominentPalette": []
        })
        .to_string();
        let red_single = serde_json::json!({
            "coveragePalette": [
                {"rank": 1, "color": "#CC3333", "category": "red", "areaCoverage": 0.4}
            ],
            "prominentPalette": []
        })
        .to_string();
        let blue_coverage_red_prominent = serde_json::json!({
            "coveragePalette": [
                {"rank": 1, "color": "#376BB5", "category": "blue", "areaCoverage": 0.8}
            ],
            "prominentPalette": [
                {"rank": 1, "color": "#E83A2F", "category": "red", "areaCoverage": 0.9}
            ]
        })
        .to_string();
        let fixtures = [
            SortFixture {
                suffix: "sort-zeta",
                name: "zeta.jpg",
                capture_time: Some("2023-02-01T00:00:00Z"),
                modified_at: 4,
                focal_length: Some(50.0),
                aperture: Some(2.8),
                iso: Some(100),
                brightness: Some(0.5),
                contrast: Some(0.3),
                saturation: Some(0.1),
                rating: 4,
                dominant_color_category: Some("red"),
                palette_json: Some(red_mixed),
            },
            SortFixture {
                suffix: "sort-alpha",
                name: "alpha.jpg",
                capture_time: Some("2023-02-01T00:00:00Z"),
                modified_at: 4,
                focal_length: Some(50.0),
                aperture: Some(2.8),
                iso: Some(100),
                brightness: Some(0.5),
                contrast: Some(0.3),
                saturation: Some(0.99),
                rating: 1,
                dominant_color_category: Some("red"),
                palette_json: Some(red_single),
            },
            SortFixture {
                suffix: "sort-beta",
                name: "beta.jpg",
                capture_time: Some("2020-01-01T00:00:00Z"),
                modified_at: 1,
                focal_length: Some(24.0),
                aperture: Some(8.0),
                iso: Some(1600),
                brightness: Some(0.2),
                contrast: Some(0.8),
                saturation: Some(0.9),
                rating: 5,
                dominant_color_category: Some("red"),
                palette_json: Some(blue_coverage_red_prominent),
            },
            SortFixture {
                suffix: "sort-gamma",
                name: "gamma.jpg",
                capture_time: None,
                modified_at: 3,
                focal_length: None,
                aperture: Some(0.0),
                iso: Some(0),
                brightness: None,
                contrast: None,
                saturation: None,
                rating: 0,
                dominant_color_category: Some("red"),
                palette_json: Some("not-json".into()),
            },
            SortFixture {
                suffix: "sort-alpha-duplicate",
                name: "alpha.jpg",
                capture_time: Some("2023-02-01T00:00:00Z"),
                modified_at: 4,
                focal_length: Some(50.0),
                aperture: Some(2.8),
                iso: Some(100),
                brightness: Some(0.5),
                contrast: Some(0.3),
                saturation: Some(0.99),
                rating: 1,
                dominant_color_category: Some("red"),
                palette_json: Some(
                    serde_json::json!({
                        "coveragePalette": [
                            {"rank": 1, "color": "#CC3333", "category": "red", "areaCoverage": 0.4}
                        ],
                        "prominentPalette": []
                    })
                    .to_string(),
                ),
            },
        ];
        let connection = repository.open().expect("open sort fixture database");
        let mut asset_ids = std::collections::HashMap::new();
        for fixture in fixtures {
            let (_, asset_id) = seed_classifiable_asset(&repository, fixture.suffix);
            asset_ids.insert(fixture.suffix, asset_id);
            connection
                .execute(
                    "UPDATE assets SET file_name=?1, capture_time=?2, modified_at=?3,
                        focal_length=?4, aperture=?5, iso=?6, rating=?7 WHERE id=?8",
                    params![
                        fixture.name,
                        fixture.capture_time,
                        fixture.modified_at,
                        fixture.focal_length,
                        fixture.aperture,
                        fixture.iso,
                        fixture.rating,
                        asset_id
                    ],
                )
                .expect("set capture and rating values");
            connection
                .execute(
                    "UPDATE tone_features SET brightness_mean=?1, contrast=?2 WHERE asset_id=?3",
                    params![fixture.brightness, fixture.contrast, asset_id],
                )
                .expect("set tone sort values");
            connection
                .execute(
                    "UPDATE color_features SET saturation_mean=?1,
                        dominant_color_category=?2, dominant_colors_json=?3 WHERE asset_id=?4",
                    params![
                        fixture.saturation,
                        fixture.dominant_color_category,
                        fixture.palette_json,
                        asset_id
                    ],
                )
                .expect("set color sort values");
        }
        drop(connection);

        let metric_connection = repository.open().expect("open palette metric fixture");
        let (zeta_red_area, zeta_red_saturation, zeta_blue_area): (
            Option<f64>,
            Option<f64>,
            Option<f64>,
        ) = metric_connection
            .query_row(
                "SELECT asset_color_area(cf.dominant_colors_json, 'red'),
                        asset_color_saturation(cf.dominant_colors_json, 'red'),
                        asset_color_area(cf.dominant_colors_json, 'blue')
                 FROM color_features cf WHERE cf.asset_id=?1",
                [asset_ids["sort-zeta"]],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("query area-weighted palette metrics");
        assert_eq!(zeta_red_area, Some(1.0), "area sums cap at 100 percent");
        assert_eq!(zeta_blue_area, None);
        assert!(
            (zeta_red_saturation.expect("red palette saturation") - (1.12 / 1.2)).abs() < 1e-12,
            "saturation comes from actual HSL swatches weighted by cluster area"
        );
        let (beta_red_area, beta_red_saturation): (Option<f64>, Option<f64>) = metric_connection
            .query_row(
                "SELECT asset_color_area(cf.dominant_colors_json, 'red'),
                        asset_color_saturation(cf.dominant_colors_json, 'red')
                 FROM color_features cf WHERE cf.asset_id=?1",
                [asset_ids["sort-beta"]],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("ignore prominent palette and global saturation");
        assert_eq!(beta_red_area, None);
        assert_eq!(beta_red_saturation, None);
        drop(metric_connection);

        let query = capture_query(AssetQueryRoot::All, AssetFilter::default());
        let cases = [
            (
                AssetSortField::FileName,
                &[
                    "alpha.jpg",
                    "alpha.jpg",
                    "beta.jpg",
                    "gamma.jpg",
                    "zeta.jpg",
                ][..],
                &[
                    "zeta.jpg",
                    "gamma.jpg",
                    "beta.jpg",
                    "alpha.jpg",
                    "alpha.jpg",
                ][..],
            ),
            (
                AssetSortField::CaptureTime,
                &[
                    "beta.jpg",
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "gamma.jpg",
                ][..],
                &[
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "beta.jpg",
                    "gamma.jpg",
                ][..],
            ),
            (
                AssetSortField::ModifiedTime,
                &[
                    "beta.jpg",
                    "gamma.jpg",
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                ][..],
                &[
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "gamma.jpg",
                    "beta.jpg",
                ][..],
            ),
            (
                AssetSortField::FocalLength,
                &[
                    "beta.jpg",
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "gamma.jpg",
                ][..],
                &[
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "beta.jpg",
                    "gamma.jpg",
                ][..],
            ),
            (
                AssetSortField::Aperture,
                &[
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "beta.jpg",
                    "gamma.jpg",
                ][..],
                &[
                    "beta.jpg",
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "gamma.jpg",
                ][..],
            ),
            (
                AssetSortField::Iso,
                &[
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "beta.jpg",
                    "gamma.jpg",
                ][..],
                &[
                    "beta.jpg",
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "gamma.jpg",
                ][..],
            ),
            (
                AssetSortField::Brightness,
                &[
                    "beta.jpg",
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "gamma.jpg",
                ][..],
                &[
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "beta.jpg",
                    "gamma.jpg",
                ][..],
            ),
            (
                AssetSortField::Saturation,
                &[
                    "zeta.jpg",
                    "beta.jpg",
                    "alpha.jpg",
                    "alpha.jpg",
                    "gamma.jpg",
                ][..],
                &[
                    "alpha.jpg",
                    "alpha.jpg",
                    "beta.jpg",
                    "zeta.jpg",
                    "gamma.jpg",
                ][..],
            ),
            (
                AssetSortField::Contrast,
                &[
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "beta.jpg",
                    "gamma.jpg",
                ][..],
                &[
                    "beta.jpg",
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "gamma.jpg",
                ][..],
            ),
            (
                AssetSortField::Rating,
                &[
                    "gamma.jpg",
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "beta.jpg",
                ][..],
                &[
                    "beta.jpg",
                    "zeta.jpg",
                    "alpha.jpg",
                    "alpha.jpg",
                    "gamma.jpg",
                ][..],
            ),
            (
                AssetSortField::ColorSaturation,
                &[
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "beta.jpg",
                    "gamma.jpg",
                ][..],
                &[
                    "zeta.jpg",
                    "alpha.jpg",
                    "alpha.jpg",
                    "beta.jpg",
                    "gamma.jpg",
                ][..],
            ),
            (
                AssetSortField::ColorArea,
                &[
                    "alpha.jpg",
                    "alpha.jpg",
                    "zeta.jpg",
                    "beta.jpg",
                    "gamma.jpg",
                ][..],
                &[
                    "zeta.jpg",
                    "alpha.jpg",
                    "alpha.jpg",
                    "beta.jpg",
                    "gamma.jpg",
                ][..],
            ),
        ];
        for (sort, ascending, descending) in cases {
            assert_order(&repository, &query, sort, SortDirection::Asc, ascending);
            assert_order(&repository, &query, sort, SortDirection::Desc, descending);
        }

        let red_area_query = AssetQuery {
            sort: AssetSortField::ColorArea,
            sort_color: Some(SortColorCategory::Red),
            direction: SortDirection::Desc,
            page: 1,
            page_size: 1,
            ..query.clone()
        };
        let first_page = repository
            .query_assets(&red_area_query)
            .expect("first color-area page");
        let second_page = repository
            .query_assets(&AssetQuery {
                page: 2,
                ..red_area_query.clone()
            })
            .expect("second color-area page");
        assert_eq!(first_page.total, 5);
        assert_eq!(first_page.items[0].file_name, "zeta.jpg");
        assert_eq!(second_page.items[0].file_name, "alpha.jpg");

        let group_page = repository
            .query_asset_groups(&red_area_query, AssetGroupBy::PrimaryCategory, 1, 20)
            .expect("query groups for color sorting");
        assert!(
            group_page
                .groups
                .iter()
                .any(|group| group.key == "photo_landscape")
        );
        let second_group_asset = repository
            .query_assets_in_group(
                &red_area_query,
                AssetGroupBy::PrimaryCategory,
                "photo_landscape",
                2,
                1,
            )
            .expect("query second sorted member in group");
        assert_eq!(second_group_asset.items[0].file_name, "alpha.jpg");

        let next_neighbor = repository
            .query_asset_neighbor(
                &red_area_query,
                asset_ids["sort-zeta"],
                AssetNeighborDirection::Next,
            )
            .expect("query next sorted neighbor")
            .expect("next sorted neighbor exists");
        assert_eq!(next_neighbor.file_name, "alpha.jpg");
        let previous_neighbor = repository
            .query_asset_neighbor(
                &red_area_query,
                asset_ids["sort-alpha"],
                AssetNeighborDirection::Previous,
            )
            .expect("query previous sorted neighbor")
            .expect("previous sorted neighbor exists");
        assert_eq!(previous_neighbor.file_name, "zeta.jpg");
        let tied_name_neighbor = repository
            .query_asset_neighbor(
                &red_area_query,
                asset_ids["sort-alpha"],
                AssetNeighborDirection::Next,
            )
            .expect("query same-name neighbor")
            .expect("same-name neighbor exists");
        assert_eq!(tied_name_neighbor.id, asset_ids["sort-alpha-duplicate"]);

        let export_snapshot = repository
            .snapshot_organization_scope_v2(&OrganizationPlanScopeV2::Query {
                query: Box::new(red_area_query.clone()),
            })
            .expect("snapshot sorted organization scope");
        assert_eq!(
            export_snapshot
                .assets
                .iter()
                .map(|asset| (asset.asset.file_name.as_str(), asset.asset.id))
                .collect::<Vec<_>>(),
            [
                ("zeta.jpg", asset_ids["sort-zeta"]),
                ("alpha.jpg", asset_ids["sort-alpha"]),
                ("alpha.jpg", asset_ids["sort-alpha-duplicate"]),
                ("beta.jpg", asset_ids["sort-beta"]),
                ("gamma.jpg", asset_ids["sort-gamma"])
            ]
        );

        let blue_area_query = AssetQuery {
            sort_color: Some(SortColorCategory::Blue),
            ..red_area_query
        };
        assert_eq!(
            names_for_query(&repository, &blue_area_query),
            [
                "beta.jpg",
                "alpha.jpg",
                "alpha.jpg",
                "gamma.jpg",
                "zeta.jpg"
            ]
        );
        assert_eq!(blue_area_query.filter, AssetFilter::default());
        assert_eq!(blue_area_query.sort_color, Some(SortColorCategory::Blue));
    }

    #[test]
    fn capture_metadata_facets_filter_scope_groups_export_and_legacy_shutters() {
        assert_eq!(
            parse_capture_shutter_seconds("1/125 sec."),
            parse_capture_shutter_seconds("0.008s")
        );
        assert_eq!(parse_capture_shutter_seconds("1/125 seconds"), Some(0.008));
        assert_eq!(parse_capture_shutter_seconds("0 sec"), None);
        assert_eq!(
            capture_camera_label(Some("  NIKON CORPORATION "), Some("Nikon   Z 8")),
            Some("Nikon Z 8".into())
        );

        let temp = tempfile::tempdir().expect("create database fixture directory");
        let repository = Repository::new(temp.path().join("capture-metadata.sqlite3"));
        repository.initialize().expect("initialize database");
        let (library_id, _) = repository
            .begin_scan(
                r"C:\fixtures\capture-metadata-source",
                "capture-metadata-source",
            )
            .expect("create source fixture");
        let (other_library_id, _) = repository
            .begin_scan(
                r"C:\fixtures\capture-metadata-other-source",
                "capture-metadata-other-source",
            )
            .expect("create other source fixture");

        let canon_first = insert_capture_metadata_fixture(
            &repository,
            library_id,
            "canon-first",
            CaptureMetadataFixture {
                camera_make: Some("Canon"),
                camera_model: Some("Canon EOS R5"),
                lens_model: Some("RF 50mm"),
                exposure_time: Some("1/125 sec"),
                aperture: Some(2.8),
                iso: Some(100),
                focal_length: Some(24.0),
            },
        );
        let canon_second = insert_capture_metadata_fixture(
            &repository,
            library_id,
            "canon-second",
            CaptureMetadataFixture {
                camera_make: Some("Canon"),
                camera_model: Some("EOS R5"),
                lens_model: Some("  RF   50mm  "),
                exposure_time: Some("0.008 s"),
                aperture: Some(2.8),
                iso: Some(100),
                focal_length: Some(50.0),
            },
        );
        let nikon = insert_capture_metadata_fixture(
            &repository,
            library_id,
            "nikon",
            CaptureMetadataFixture {
                camera_make: Some("NIKON CORPORATION"),
                camera_model: Some("Nikon Z 8"),
                lens_model: Some("RF 50mm"),
                exposure_time: Some("1/1000 sec."),
                aperture: Some(4.0),
                iso: Some(100),
                focal_length: Some(105.0),
            },
        );
        insert_capture_metadata_fixture(
            &repository,
            library_id,
            "missing-metadata",
            CaptureMetadataFixture {
                camera_make: None,
                camera_model: None,
                lens_model: None,
                exposure_time: None,
                aperture: None,
                iso: None,
                focal_length: None,
            },
        );
        insert_capture_metadata_fixture(
            &repository,
            other_library_id,
            "sony",
            CaptureMetadataFixture {
                camera_make: Some("Sony"),
                camera_model: Some("ILCE-7M4"),
                lens_model: Some("FE 24-70mm"),
                exposure_time: Some("1/60 seconds"),
                aperture: Some(10.0),
                iso: Some(64),
                focal_length: Some(105.0),
            },
        );

        let connection = repository.open().expect("open fixture database");
        for asset_id in [canon_first, canon_second] {
            connection
                .execute(
                    "INSERT INTO tone_features(
                         asset_id, tone_label, algorithm_version, analyzed_at
                     ) VALUES(?1, 'mid_tone', 'test', ?2)",
                    params![asset_id, now()],
                )
                .expect("insert tone fixture");
        }
        connection
            .execute(
                "INSERT INTO collections(name, description, created_at, updated_at)
                 VALUES('Capture metadata set', '', ?1, ?1)",
                [now()],
            )
            .expect("create collection fixture");
        let collection_id = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO collection_assets(collection_id, asset_id, added_at)
                 VALUES(?1, ?2, ?3), (?1, ?4, ?3)",
                params![collection_id, canon_first, now(), nikon],
            )
            .expect("insert collection members");
        drop(connection);
        crate::workflow::set_favorite(&repository, canon_first, true)
            .expect("mark capture metadata favorite");

        let source_query = capture_query(
            AssetQueryRoot::Source { library_id },
            AssetFilter::default(),
        );
        let cameras = repository
            .query_capture_metadata_options(&source_query, CaptureMetadataField::Camera)
            .expect("camera facet options");
        assert_eq!(
            cameras
                .iter()
                .map(|option| (option.value.as_str(), option.asset_count))
                .collect::<Vec<_>>(),
            [("Canon EOS R5", 2), ("Nikon Z 8", 1)]
        );
        let lenses = repository
            .query_capture_metadata_options(&source_query, CaptureMetadataField::Lens)
            .expect("lens facet options");
        assert_eq!(
            lenses
                .iter()
                .map(|option| (option.value.as_str(), option.asset_count))
                .collect::<Vec<_>>(),
            [("RF 50mm", 3)]
        );
        let focal_lengths = repository
            .query_capture_metadata_options(&source_query, CaptureMetadataField::FocalLength)
            .expect("focal length options");
        assert_eq!(
            focal_lengths
                .iter()
                .map(|option| option.value.as_str())
                .collect::<Vec<_>>(),
            ["24", "50", "105"]
        );
        assert_eq!(focal_lengths[0].label, "24 mm");
        let shutters = repository
            .query_capture_metadata_options(&source_query, CaptureMetadataField::Shutter)
            .expect("shutter options");
        assert_eq!(
            shutters
                .iter()
                .map(|option| (option.value.as_str(), option.asset_count))
                .collect::<Vec<_>>(),
            [("0.001", 1), ("0.008", 2)]
        );
        assert_eq!(shutters[1].label, "1/125 s");
        let apertures = repository
            .query_capture_metadata_options(&source_query, CaptureMetadataField::Aperture)
            .expect("aperture options");
        assert_eq!(
            apertures
                .iter()
                .map(|option| option.value.as_str())
                .collect::<Vec<_>>(),
            ["2.8", "4"]
        );
        assert_eq!(apertures[0].label, "f/2.8");
        let iso = repository
            .query_capture_metadata_options(&source_query, CaptureMetadataField::Iso)
            .expect("ISO options");
        assert_eq!(
            iso.iter()
                .map(|option| option.value.as_str())
                .collect::<Vec<_>>(),
            ["100"]
        );
        assert_eq!(iso[0].label, "ISO 100");

        let same_field_or_query = capture_query(
            AssetQueryRoot::Source { library_id },
            AssetFilter {
                capture_metadata: crate::models::CaptureMetadataFilter {
                    camera: vec!["Canon EOS R5".into(), "Nikon Z 8".into()],
                    ..crate::models::CaptureMetadataFilter::default()
                },
                ..AssetFilter::default()
            },
        );
        assert_eq!(
            repository
                .query_assets(&same_field_or_query)
                .expect("same-field capture selections use OR")
                .total,
            3
        );

        let selected_query = capture_query(
            AssetQueryRoot::Source { library_id },
            AssetFilter {
                tone_labels: vec!["mid_tone".into()],
                capture_metadata: crate::models::CaptureMetadataFilter {
                    camera: vec!["Canon EOS R5".into()],
                    iso: vec!["100".into()],
                    ..crate::models::CaptureMetadataFilter::default()
                },
                ..AssetFilter::default()
            },
        );
        let matching_page = repository
            .query_assets(&selected_query)
            .expect("cross-field filtered page");
        assert_eq!(matching_page.total, 2);
        assert_eq!(
            matching_page.items.len(),
            1,
            "page size remains independent"
        );
        let camera_options = repository
            .query_capture_metadata_options(&selected_query, CaptureMetadataField::Camera)
            .expect("camera facet ignores only its own selected values");
        assert_eq!(
            camera_options
                .iter()
                .map(|option| (option.value.as_str(), option.asset_count))
                .collect::<Vec<_>>(),
            [("Canon EOS R5", 2)]
        );
        let group_page = repository
            .query_asset_groups(&selected_query, AssetGroupBy::Rating, 1, 20)
            .expect("group filtered assets");
        assert_eq!(group_page.global_unique_total, 2);
        let grouped_assets = repository
            .query_assets_in_group(&selected_query, AssetGroupBy::Rating, "0", 1, 20)
            .expect("assets in filtered group");
        assert_eq!(grouped_assets.total, 2);
        let workflow_snapshot = repository
            .snapshot_organization_scope_v2(&OrganizationPlanScopeV2::Query {
                query: Box::new(selected_query.clone()),
            })
            .expect("query-scope export snapshot");
        assert_eq!(workflow_snapshot.assets.len(), 2);

        let camera_self_exclusion = capture_query(
            AssetQueryRoot::Source { library_id },
            AssetFilter {
                capture_metadata: crate::models::CaptureMetadataFilter {
                    camera: vec!["Canon EOS R5".into()],
                    iso: vec!["100".into()],
                    ..crate::models::CaptureMetadataFilter::default()
                },
                ..AssetFilter::default()
            },
        );
        let camera_options = repository
            .query_capture_metadata_options(&camera_self_exclusion, CaptureMetadataField::Camera)
            .expect("camera options preserve ISO filter");
        assert_eq!(
            camera_options
                .iter()
                .map(|option| (option.value.as_str(), option.asset_count))
                .collect::<Vec<_>>(),
            [("Canon EOS R5", 2), ("Nikon Z 8", 1)]
        );

        let all_query = capture_query(AssetQueryRoot::All, AssetFilter::default());
        let all_cameras = repository
            .query_capture_metadata_options(&all_query, CaptureMetadataField::Camera)
            .expect("all-source camera options");
        assert_eq!(
            all_cameras
                .iter()
                .map(|option| (option.value.as_str(), option.asset_count))
                .collect::<Vec<_>>(),
            [("Canon EOS R5", 2), ("Nikon Z 8", 1), ("Sony ILCE-7M4", 1)]
        );
        assert_eq!(
            all_cameras
                .iter()
                .map(|option| option.asset_count)
                .sum::<i64>(),
            4,
            "missing camera metadata stays out of the facet"
        );
        let all_iso = repository
            .query_capture_metadata_options(&all_query, CaptureMetadataField::Iso)
            .expect("all-source ISO options");
        assert_eq!(
            all_iso
                .iter()
                .map(|option| option.value.as_str())
                .collect::<Vec<_>>(),
            ["64", "100"]
        );
        let favorite_cameras = repository
            .query_capture_metadata_options(
                &capture_query(AssetQueryRoot::Favorites, AssetFilter::default()),
                CaptureMetadataField::Camera,
            )
            .expect("favorite camera options");
        assert_eq!(favorite_cameras.len(), 1);
        assert_eq!(favorite_cameras[0].value, "Canon EOS R5");
        let collection_cameras = repository
            .query_capture_metadata_options(
                &capture_query(
                    AssetQueryRoot::Collection { collection_id },
                    AssetFilter::default(),
                ),
                CaptureMetadataField::Camera,
            )
            .expect("collection camera options");
        assert_eq!(
            collection_cameras
                .iter()
                .map(|option| option.value.as_str())
                .collect::<Vec<_>>(),
            ["Canon EOS R5", "Nikon Z 8"]
        );

        let too_many_values_query = capture_query(
            AssetQueryRoot::All,
            AssetFilter {
                capture_metadata: crate::models::CaptureMetadataFilter {
                    camera: vec!["Canon EOS R5".into(); MAX_CAPTURE_METADATA_FILTER_VALUES + 1],
                    ..crate::models::CaptureMetadataFilter::default()
                },
                ..AssetFilter::default()
            },
        );
        assert!(validate_asset_query(&too_many_values_query).is_err());
    }

    fn insert_organization_plan(connection: &Connection, plan_id: &str, created_at: &str) {
        connection
            .execute(
                "INSERT INTO organization_plans_v2(
                    id, snapshot_version, query_version, scope_json, rules_json,
                    target_parent_path, target_parent_identity_json, target_child_name,
                    target_root_path, target_root_state, protected_roots_json, summary_json,
                    snapshot_blake3, status, created_at, updated_at
                 ) VALUES(?1, 1, 1, '{}', '{}', 'C:/target', '{}', 'child',
                          'C:/target/child', 'expected_absent', '[]', '{}', 'blake3',
                          'ready', ?2, ?2)",
                params![plan_id, created_at],
            )
            .expect("organization plan");
    }

    fn insert_organization_plan_item(
        connection: &Connection,
        plan_id: &str,
        ordinal: i64,
        asset_id: i64,
        library_id: i64,
    ) {
        connection
            .execute(
                "INSERT INTO organization_plan_items_v2(
                    plan_id, ordinal, asset_id, library_id, source_root_path,
                    source_root_identity_json, source_path, source_relative_path,
                    source_file_identity_json, source_fingerprint_blake3, source_size,
                    source_modified_at, classification_revision, target_relative_path,
                    target_path, target_path_key, conflict_decision, item_status,
                    variables_json, issues_json, snapshot_json
                 ) VALUES(?1, ?2, ?3, ?4, 'C:/source', '{}', 'C:/source/a.jpg', 'a.jpg',
                          '{}', 'blake3', 100, 1, 1, 'a.jpg', 'C:/target/a.jpg',
                          'c:/target/a.jpg', 'none', 'pending', '{}', '[]', '{}')",
                params![plan_id, ordinal, asset_id, library_id],
            )
            .expect("organization plan item");
    }

    fn insert_copy_export_job(connection: &Connection, job_id: &str, plan_id: &str, state: &str) {
        connection
            .execute(
                "INSERT INTO copy_export_jobs(
                    id, plan_id, state, target_root_path, protected_roots_json,
                    created_at, updated_at
                 ) VALUES(?1, ?2, ?3, 'C:/target', '[]', ?4, ?4)",
                params![job_id, plan_id, state, now()],
            )
            .expect("copy export job");
    }

    fn insert_copy_export_job_item(connection: &Connection, job_id: &str, ordinal: i64) {
        connection
            .execute(
                "INSERT INTO copy_export_job_items(
                    job_id, item_ordinal, asset_id, source_path, source_file_identity_json,
                    source_fingerprint_blake3, target_path, state, created_at, updated_at
                 ) VALUES(?1, ?2, 9001, 'C:/source/a.jpg', '{}', 'blake3',
                          'C:/target/a.jpg', 'pending', ?3, ?3)",
                params![job_id, ordinal, now()],
            )
            .expect("copy export job item");
    }

    fn insert_file_operation_log(connection: &Connection, log_id: &str, job_id: &str) {
        connection
            .execute(
                "INSERT INTO file_operation_log(
                    id, job_id, item_ordinal, operation_kind, state, intent_json, created_at
                 ) VALUES(?1, ?2, 1, 'copy', 'prepared', '{}', ?3)",
                params![log_id, job_id, now()],
            )
            .expect("file operation log");
    }

    #[test]
    fn prune_organization_history_drops_orphaned_plans_and_keeps_jobs_needing_attention() {
        let temp = lookup_opt_tempdir();
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let connection = repository.open().expect("open database");

        // Every item points at a library that no longer exists.
        insert_organization_plan(&connection, "plan-orphaned", "2026-01-01T00:00:00Z");
        insert_organization_plan_item(&connection, "plan-orphaned", 1, 9001, 9001);
        insert_copy_export_job(&connection, "job-orphaned", "plan-orphaned", "completed");
        insert_copy_export_job_item(&connection, "job-orphaned", 1);
        insert_file_operation_log(&connection, "log-orphaned", "job-orphaned");

        // Also orphaned, but a running job still needs its plan.
        insert_organization_plan(&connection, "plan-running", "2026-01-02T00:00:00Z");
        insert_organization_plan_item(&connection, "plan-running", 1, 9002, 9002);
        insert_copy_export_job(&connection, "job-running", "plan-running", "running");
        insert_copy_export_job_item(&connection, "job-running", 1);
        insert_file_operation_log(&connection, "log-running", "job-running");
        drop(connection);

        let pruned = repository
            .prune_organization_history(20)
            .expect("prune organization history");
        assert_eq!(pruned, 1);

        let connection = repository.open().expect("reopen database");
        let plan_exists = |plan_id: &str| -> bool {
            connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM organization_plans_v2 WHERE id=?1)",
                    [plan_id],
                    |row| row.get(0),
                )
                .expect("plan existence")
        };
        assert!(!plan_exists("plan-orphaned"));
        assert!(plan_exists("plan-running"));
        for (table, column, value) in [
            ("organization_plan_items_v2", "plan_id", "plan-orphaned"),
            ("copy_export_jobs", "plan_id", "plan-orphaned"),
            ("copy_export_job_items", "job_id", "job-orphaned"),
            ("file_operation_log", "job_id", "job-orphaned"),
        ] {
            let remaining: i64 = connection
                .query_row(
                    &format!("SELECT COUNT(*) FROM {table} WHERE {column}=?1"),
                    [value],
                    |row| row.get(0),
                )
                .expect("residual rows");
            assert_eq!(remaining, 0, "{table} must not keep orphaned rows");
        }
        let kept_items: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM organization_plan_items_v2 WHERE plan_id='plan-running'",
                [],
                |row| row.get(0),
            )
            .expect("kept items");
        assert_eq!(kept_items, 1);
    }

    #[test]
    fn prune_organization_history_keeps_only_the_newest_plans_within_retention() {
        let temp = lookup_opt_tempdir();
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, _) = repository
            .begin_scan("C:\\fixtures\\retention", "retention")
            .expect("begin scan");
        repository
            .cancel_scan("retention", library_id)
            .expect("cancel scan");
        let connection = repository.open().expect("open database");
        insert_organization_plan(&connection, "plan-old", "2026-01-01T00:00:00Z");
        insert_organization_plan_item(&connection, "plan-old", 1, 1, library_id);
        insert_organization_plan(&connection, "plan-new", "2026-02-01T00:00:00Z");
        insert_organization_plan_item(&connection, "plan-new", 1, 1, library_id);
        drop(connection);

        let pruned = repository
            .prune_organization_history(1)
            .expect("prune organization history");
        assert_eq!(pruned, 1);

        let connection = repository.open().expect("reopen database");
        let remaining: Vec<String> = connection
            .prepare("SELECT id FROM organization_plans_v2 ORDER BY id")
            .expect("prepare")
            .query_map([], |row| row.get::<_, String>(0))
            .expect("query")
            .collect::<Result<Vec<_>, _>>()
            .expect("rows");
        assert_eq!(remaining, vec!["plan-new".to_string()]);
    }

    #[test]
    fn referenced_thumbnail_cache_paths_follow_live_assets_only() {
        let temp = lookup_opt_tempdir();
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, generation) = repository
            .begin_scan("C:\\fixtures\\referenced", "referenced")
            .expect("begin scan");
        repository
            .cancel_scan("referenced", library_id)
            .expect("cancel scan");
        let cache_path = temp.path().join("kept-thumb.jpg");
        let connection = repository.open().expect("open database");
        connection
            .execute(
                "INSERT INTO assets(
                    library_id, asset_identity_key, absolute_path, relative_path, file_name,
                    extension, file_size, modified_at, fingerprint, file_status, scan_status,
                    analysis_status, first_seen_at, last_seen_at, last_seen_scan
                 ) VALUES(?1, 'c:/fixtures/referenced/photo.jpg',
                          'C:\\fixtures\\referenced\\photo.jpg', 'photo.jpg', 'photo.jpg',
                          'jpg', 100, 1, 'fingerprint', 'present', 'indexed', 'completed',
                          ?2, ?2, ?3)",
                params![library_id, now(), generation],
            )
            .expect("asset");
        let asset_id = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO thumbnails(
                    asset_id, cache_path, spec, source_modified_at, source_size, status,
                    updated_at
                 ) VALUES(?1, ?2, ?3, 1, 100, 'ready', ?4)",
                params![
                    asset_id,
                    cache_path.to_string_lossy().into_owned(),
                    crate::imaging::THUMBNAIL_SPEC,
                    now()
                ],
            )
            .expect("thumbnail");
        drop(connection);

        let referenced = repository
            .referenced_thumbnail_cache_paths()
            .expect("referenced paths");
        assert_eq!(
            referenced,
            HashSet::from([cache_path.to_string_lossy().into_owned()])
        );

        repository
            .remove_library(library_id)
            .expect("remove library");
        let referenced = repository
            .referenced_thumbnail_cache_paths()
            .expect("referenced paths after removal");
        assert!(referenced.is_empty());
    }

    #[test]
    fn reclaim_unused_space_hands_freed_pages_back_to_the_filesystem() {
        let temp = lookup_opt_tempdir();
        let repository = Repository::new(temp.path().join("database.sqlite3"));
        repository.initialize().expect("initialize");
        let (library_id, generation) = repository
            .begin_scan("C:\\fixtures\\reclaim", "reclaim")
            .expect("begin scan");
        repository
            .cancel_scan("reclaim", library_id)
            .expect("cancel scan");
        let connection = repository.open().expect("open database");
        for index in 0..400 {
            connection
                .execute(
                    "INSERT INTO assets(
                        library_id, asset_identity_key, absolute_path, relative_path,
                        file_name, extension, file_size, modified_at, fingerprint,
                        file_status, scan_status, analysis_status, first_seen_at,
                        last_seen_at, last_seen_scan
                     ) VALUES(?1, ?2, ?3, 'photo.jpg', 'photo.jpg', 'jpg', 100, 1, ?4,
                              'present', 'indexed', 'completed', ?5, ?5, ?6)",
                    params![
                        library_id,
                        format!("c:/fixtures/reclaim/photo-{index}.jpg"),
                        format!("C:\\fixtures\\reclaim\\photo-{index}.jpg"),
                        format!("fingerprint-{index}"),
                        now(),
                        generation
                    ],
                )
                .expect("asset");
        }
        drop(connection);

        repository
            .remove_library(library_id)
            .expect("remove library");
        let freelist_before: i64 = repository
            .open()
            .expect("open database")
            .query_row("PRAGMA freelist_count", [], |row| row.get(0))
            .expect("freelist before");
        assert!(
            freelist_before > 0,
            "deleting a library must leave free pages behind"
        );

        let report = repository.reclaim_unused_space().expect("reclaim");
        assert!(report.freed_pages > 0);
        assert_eq!(report.freed_bytes, report.freed_pages * report.page_size);
        let freelist_after: i64 = repository
            .open()
            .expect("reopen database")
            .query_row("PRAGMA freelist_count", [], |row| row.get(0))
            .expect("freelist after");
        assert_eq!(freelist_after, 0);

        let second = repository.reclaim_unused_space().expect("second reclaim");
        assert_eq!(second.freed_pages, 0);
        assert_eq!(second.freed_bytes, 0);
        assert!(!second.vacuumed);
    }
}
