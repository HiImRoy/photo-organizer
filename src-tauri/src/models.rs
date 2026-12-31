use serde::{Deserialize, Serialize};

use crate::classification::EffectiveClassification;
use crate::export_file_safety::DurableFileIdentity;

pub const ASSET_QUERY_VERSION: u8 = 2;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BatchRatingChange {
    pub rating: Option<i64>,
    pub delta: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySummary {
    pub id: i64,
    pub root_path: String,
    pub name: String,
    pub source_path: String,
    pub source_identity_key: String,
    pub parent_library_id: Option<i64>,
    pub display_order: i64,
    pub created_at: String,
    pub last_scan_at: Option<String>,
    pub status: String,
    pub asset_count: i64,
    pub present_count: i64,
    pub missing_count: i64,
    pub semantic_pending_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AssetListItem {
    pub id: i64,
    pub library_id: i64,
    pub absolute_path: String,
    pub relative_path: String,
    pub file_name: String,
    pub extension: String,
    pub file_size: i64,
    pub modified_at: i64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub orientation: Option<u32>,
    pub capture_time: Option<String>,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub lens_model: Option<String>,
    pub exposure_time: Option<String>,
    pub aperture: Option<f64>,
    pub iso: Option<i64>,
    pub focal_length: Option<f64>,
    pub file_status: String,
    pub scan_status: String,
    pub analysis_status: String,
    pub error_message: Option<String>,
    pub thumbnail_available: bool,
    pub brightness: Option<f64>,
    pub contrast: Option<f64>,
    pub tone_label: Option<String>,
    pub saturation: Option<f64>,
    pub chroma: Option<f64>,
    pub saturation_label: Option<String>,
    pub dominant_color: Option<String>,
    pub dominant_color_category: Option<String>,
    pub color_palette: Option<ColorPalette>,
    pub neutral_ratio: Option<f64>,
    pub dominant_color_coverage: Option<f64>,
    pub semantic_status: String,
    pub semantic_error: Option<String>,
    pub semantic_analyzed_at: Option<String>,
    pub rating: i64,
    pub color_label: Option<String>,
    #[serde(skip)]
    pub is_favorite: bool,
    pub semantic_labels: Vec<SemanticLabelResult>,
    pub classification: EffectiveClassification,
}

/// The grid contract intentionally excludes source paths and EXIF-heavy fields.
/// Detail views use `AssetDetail`; organization code keeps using `AssetListItem`
/// because it needs the source snapshot and relative path.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AssetGridItem {
    pub id: i64,
    pub library_id: i64,
    pub file_name: String,
    pub extension: String,
    pub file_size: i64,
    pub modified_at: i64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub orientation: Option<u32>,
    pub capture_time: Option<String>,
    pub file_status: String,
    pub scan_status: String,
    pub analysis_status: String,
    pub error_message: Option<String>,
    pub rating: i64,
    pub color_label: Option<String>,
    pub thumbnail_available: bool,
    pub brightness: Option<f64>,
    pub contrast: Option<f64>,
    pub tone_label: Option<String>,
    pub saturation: Option<f64>,
    pub chroma: Option<f64>,
    pub saturation_label: Option<String>,
    pub dominant_color: Option<String>,
    pub dominant_color_category: Option<String>,
    pub color_palette: Option<ColorPalette>,
    pub neutral_ratio: Option<f64>,
    pub dominant_color_coverage: Option<f64>,
    pub semantic_status: String,
    pub semantic_error: Option<String>,
    pub semantic_analyzed_at: Option<String>,
    pub semantic_labels: Vec<SemanticLabelResult>,
    pub classification: EffectiveClassification,
}

impl From<&AssetListItem> for AssetGridItem {
    fn from(asset: &AssetListItem) -> Self {
        Self {
            id: asset.id,
            library_id: asset.library_id,
            file_name: asset.file_name.clone(),
            extension: asset.extension.clone(),
            file_size: asset.file_size,
            modified_at: asset.modified_at,
            width: asset.width,
            height: asset.height,
            orientation: asset.orientation,
            capture_time: asset.capture_time.clone(),
            file_status: asset.file_status.clone(),
            scan_status: asset.scan_status.clone(),
            analysis_status: asset.analysis_status.clone(),
            error_message: asset.error_message.clone(),
            rating: asset.rating,
            color_label: asset.color_label.clone(),
            thumbnail_available: asset.thumbnail_available,
            brightness: asset.brightness,
            contrast: asset.contrast,
            tone_label: asset.tone_label.clone(),
            saturation: asset.saturation,
            chroma: asset.chroma,
            saturation_label: asset.saturation_label.clone(),
            dominant_color: asset.dominant_color.clone(),
            dominant_color_category: asset.dominant_color_category.clone(),
            color_palette: asset.color_palette.clone(),
            neutral_ratio: asset.neutral_ratio,
            dominant_color_coverage: asset.dominant_color_coverage,
            semantic_status: asset.semantic_status.clone(),
            semantic_error: asset.semantic_error.clone(),
            semantic_analyzed_at: asset.semantic_analyzed_at.clone(),
            semantic_labels: asset.semantic_labels.clone(),
            classification: asset.classification.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AssetDetail {
    #[serde(flatten)]
    pub asset: AssetListItem,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SemanticLabelResult {
    pub label_id: String,
    pub display_name: String,
    pub category_group: String,
    pub similarity: f64,
    pub threshold: f64,
    pub model_name: String,
    pub model_version: String,
    pub analysis_version: String,
    pub taxonomy_version: String,
    pub analyzed_at: String,
    pub is_manual: bool,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AssetPage {
    pub items: Vec<AssetGridItem>,
    pub total: i64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AssetGroupBy {
    PrimaryCategory,
    AuxiliaryTag,
    Tone,
    SaturationLevel,
    DominantColor,
    Rating,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AssetNeighborDirection {
    Next,
    Previous,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetGroupSummary {
    /// Stable machine key. Missing values use `__missing__` and never use the
    /// localized display label as an identifier.
    pub key: String,
    pub label: Option<String>,
    pub unique_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetGroupPage {
    pub groups: Vec<AssetGroupSummary>,
    pub group_count: i64,
    pub global_unique_total: i64,
    pub page: u32,
    pub page_size: u32,
}

/// The database root for a browse query. A Source is a physical scan root;
/// Collections are virtual many-to-many memberships and never change an
/// asset's `library_id`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AssetQueryRoot {
    All,
    Source {
        #[serde(rename = "libraryId", alias = "library_id")]
        library_id: i64,
    },
    Collection {
        #[serde(rename = "collectionId", alias = "collection_id")]
        collection_id: i64,
    },
    Favorites,
}

#[cfg(test)]
mod tests {
    use super::{
        ASSET_QUERY_VERSION, AssetQuery, AssetQueryRoot, AssetSortField, CaptureMetadataField,
        CaptureMetadataFilter, CaptureMetadataOption, SortColorCategory,
    };

    #[test]
    fn asset_query_root_accepts_camel_case_ipc_ids() {
        let query: AssetQuery = serde_json::from_value(serde_json::json!({
            "version": ASSET_QUERY_VERSION,
            "root": { "kind": "source", "libraryId": 7 },
            "includeDescendants": true,
            "filter": {},
            "sort": "file_name",
            "direction": "desc",
            "page": 1,
            "pageSize": 120
        }))
        .expect("camelCase asset query should deserialize");

        assert_eq!(query.root, AssetQueryRoot::Source { library_id: 7 });
        assert_eq!(
            query.filter.capture_metadata,
            CaptureMetadataFilter::default()
        );

        let encoded = serde_json::to_value(query).expect("asset query should serialize");
        assert_eq!(encoded["root"]["libraryId"], 7);
        assert!(encoded["root"].get("library_id").is_none());
    }

    #[test]
    fn capture_metadata_filter_and_field_use_camel_case_wire_names() {
        let query: AssetQuery = serde_json::from_value(serde_json::json!({
            "version": ASSET_QUERY_VERSION,
            "root": { "kind": "all" },
            "filter": {
                "captureMetadata": {
                    "camera": ["Canon EOS R5"],
                    "lens": ["RF 50mm"],
                    "focalLength": ["50"],
                    "shutter": ["0.008"],
                    "aperture": ["2.8"],
                    "iso": ["100"]
                }
            },
            "sort": "file_name",
            "direction": "asc",
            "page": 1,
            "pageSize": 50
        }))
        .expect("capture metadata filter should deserialize");

        assert_eq!(query.filter.capture_metadata.camera, ["Canon EOS R5"]);
        assert_eq!(query.filter.capture_metadata.focal_length, ["50"]);
        assert_eq!(
            serde_json::to_value(CaptureMetadataField::FocalLength).expect("serialize field"),
            "focalLength"
        );
        assert_eq!(
            serde_json::to_value(query).expect("serialize query")["filter"]["captureMetadata"]["shutter"],
            serde_json::json!(["0.008"])
        );
        let option = serde_json::to_value(CaptureMetadataOption {
            value: "0.008".into(),
            label: "1/125 s".into(),
            asset_count: 3,
        })
        .expect("serialize option");
        assert_eq!(option["assetCount"], 3);
        assert!(option.get("asset_count").is_none());
    }

    #[test]
    fn asset_sort_wire_contract_has_optional_color_and_metadata_fields() {
        let legacy: AssetQuery = serde_json::from_value(serde_json::json!({
            "version": ASSET_QUERY_VERSION,
            "root": { "kind": "all" },
            "filter": {},
            "sort": "file_name",
            "direction": "asc",
            "page": 1,
            "pageSize": 50
        }))
        .expect("legacy query without sortColor should deserialize");
        assert_eq!(legacy.sort_color, None);
        assert!(
            serde_json::to_value(&legacy)
                .expect("serialize legacy query")
                .get("sortColor")
                .is_none()
        );

        let color_query: AssetQuery = serde_json::from_value(serde_json::json!({
            "version": ASSET_QUERY_VERSION,
            "root": { "kind": "all" },
            "filter": {},
            "sort": "color_saturation",
            "sortColor": "blue",
            "direction": "desc",
            "page": 1,
            "pageSize": 50
        }))
        .expect("color sort query should deserialize");
        assert_eq!(color_query.sort, AssetSortField::ColorSaturation);
        assert_eq!(color_query.sort_color, Some(SortColorCategory::Blue));
        let serialized = serde_json::to_value(color_query).expect("serialize color query");
        assert_eq!(serialized["sortColor"], "blue");
        assert!(
            serde_json::from_value::<AssetQuery>(serde_json::json!({
                "version": ASSET_QUERY_VERSION,
                "root": { "kind": "all" },
                "filter": {},
                "sort": "file_name",
                "sortColor": "red'); DROP TABLE assets;--",
                "direction": "asc",
                "page": 1,
                "pageSize": 50
            }))
            .is_err()
        );

        for sort_name in [
            "focal_length",
            "aperture",
            "iso",
            "contrast",
            "rating",
            "color_saturation",
            "color_area",
        ] {
            assert!(AssetSortField::parse(sort_name).is_some(), "{sort_name}");
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AssetQuery {
    pub version: u8,
    pub root: AssetQueryRoot,
    #[serde(default = "default_include_descendants")]
    pub include_descendants: bool,
    pub filter: AssetFilter,
    pub sort: AssetSortField,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort_color: Option<SortColorCategory>,
    pub direction: SortDirection,
    pub page: u32,
    pub page_size: u32,
}

fn default_include_descendants() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SemanticMatchMode {
    #[default]
    Any,
    All,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum RatingComparison {
    #[default]
    Gte,
    Eq,
    Lte,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AssetFilter {
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub primary_categories: Vec<String>,
    #[serde(default)]
    pub auxiliary_tags: Vec<String>,
    #[serde(default)]
    pub excluded_auxiliary_tags: Vec<String>,
    #[serde(default)]
    pub semantic_match: SemanticMatchMode,
    #[serde(default)]
    pub tone_labels: Vec<String>,
    #[serde(default)]
    pub color_categories: Vec<String>,
    #[serde(default)]
    pub saturation_levels: Vec<String>,
    #[serde(default)]
    pub ratings: Vec<i64>,
    #[serde(default)]
    pub rating_comparison: RatingComparison,
    #[serde(default)]
    pub color_labels: Vec<String>,
    #[serde(default)]
    pub unlabeled_only: bool,
    #[serde(default)]
    pub excluded_collection_id: Option<i64>,
    #[serde(default)]
    pub orientations: Vec<String>,
    #[serde(default)]
    pub aspect_ratios: Vec<String>,
    #[serde(default)]
    pub formats: Vec<String>,
    #[serde(default)]
    pub min_long_edge: Option<i64>,
    #[serde(default)]
    pub max_long_edge: Option<i64>,
    #[serde(default)]
    pub color_hue_center: Option<f64>,
    #[serde(default)]
    pub color_hue_width: Option<f64>,
    /// Frontend strictness preference for hue matching. `None` keeps
    /// compatibility with older callers and uses the safe default in SQL.
    #[serde(default)]
    pub color_hue_strictness: Option<f64>,
    #[serde(default)]
    pub brightness_min: Option<f64>,
    #[serde(default)]
    pub brightness_max: Option<f64>,
    #[serde(default)]
    pub saturation_min: Option<f64>,
    #[serde(default)]
    pub saturation_max: Option<f64>,
    #[serde(default)]
    pub captured_from: Option<String>,
    #[serde(default)]
    pub captured_to: Option<String>,
    #[serde(default)]
    pub captured_time_from: Option<String>,
    #[serde(default)]
    pub captured_time_to: Option<String>,
    #[serde(default)]
    pub analysis_status: Option<String>,
    #[serde(default)]
    pub capture_metadata: CaptureMetadataFilter,
    /// V1 compatibility field. V2 callers should express this as root.
    #[serde(default)]
    pub favorite_only: bool,
    /// V1 compatibility field. V2 callers should express this as root.
    #[serde(default)]
    pub collection_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CaptureMetadataFilter {
    #[serde(default)]
    pub camera: Vec<String>,
    #[serde(default)]
    pub lens: Vec<String>,
    #[serde(default)]
    pub focal_length: Vec<String>,
    #[serde(default)]
    pub shutter: Vec<String>,
    #[serde(default)]
    pub aperture: Vec<String>,
    #[serde(default)]
    pub iso: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CaptureMetadataField {
    Camera,
    Lens,
    FocalLength,
    Shutter,
    Aperture,
    Iso,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CaptureMetadataOption {
    pub value: String,
    pub label: String,
    pub asset_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FolderSummary {
    pub relative_path: String,
    pub asset_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SemanticGroupSummary {
    pub label_id: String,
    pub display_name: String,
    pub category_group: String,
    pub asset_count: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AssetSortField {
    #[default]
    FileName,
    CaptureTime,
    ModifiedTime,
    FocalLength,
    Aperture,
    Iso,
    Brightness,
    Saturation,
    Contrast,
    Rating,
    ColorSaturation,
    ColorArea,
}

impl AssetSortField {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "file_name" => Some(Self::FileName),
            "capture_time" => Some(Self::CaptureTime),
            "modified_time" => Some(Self::ModifiedTime),
            "focal_length" => Some(Self::FocalLength),
            "aperture" => Some(Self::Aperture),
            "iso" => Some(Self::Iso),
            "brightness" => Some(Self::Brightness),
            "saturation" => Some(Self::Saturation),
            "contrast" => Some(Self::Contrast),
            "rating" => Some(Self::Rating),
            "color_saturation" => Some(Self::ColorSaturation),
            "color_area" => Some(Self::ColorArea),
            _ => None,
        }
    }

    pub fn sql_expression(self, sort_color: SortColorCategory) -> String {
        match self {
            Self::FileName => "a.file_name COLLATE NOCASE".into(),
            Self::CaptureTime => "a.capture_time".into(),
            Self::ModifiedTime => "a.modified_at".into(),
            Self::FocalLength => "CASE WHEN a.focal_length > 0 THEN a.focal_length END".into(),
            Self::Aperture => "CASE WHEN a.aperture > 0 THEN a.aperture END".into(),
            Self::Iso => "CASE WHEN a.iso > 0 THEN a.iso END".into(),
            Self::Brightness => "tf.brightness_mean".into(),
            Self::Saturation => "cf.saturation_mean".into(),
            Self::Contrast => "tf.contrast".into(),
            Self::Rating => "a.rating".into(),
            Self::ColorSaturation => format!(
                "asset_color_saturation(cf.dominant_colors_json, '{}')",
                sort_color.as_sql_value()
            ),
            Self::ColorArea => format!(
                "asset_color_area(cf.dominant_colors_json, '{}')",
                sort_color.as_sql_value()
            ),
        }
    }

    /// Put missing metadata last for either direction, then apply the requested
    /// direction to the value. Color is an enum-backed SQL literal.
    pub fn order_by_sql(self, direction: SortDirection, sort_color: SortColorCategory) -> String {
        let expression = self.sql_expression(sort_color);
        format!("{expression} {} NULLS LAST", direction.sql())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SortColorCategory {
    #[default]
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Purple,
}

impl SortColorCategory {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "red" => Some(Self::Red),
            "orange" => Some(Self::Orange),
            "yellow" => Some(Self::Yellow),
            "green" => Some(Self::Green),
            "cyan" => Some(Self::Cyan),
            "blue" => Some(Self::Blue),
            "purple" => Some(Self::Purple),
            _ => None,
        }
    }

    pub const fn as_sql_value(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Cyan => "cyan",
            Self::Blue => "blue",
            Self::Purple => "purple",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SortDirection {
    #[default]
    Asc,
    Desc,
}

impl SortDirection {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "asc" => Some(Self::Asc),
            "desc" => Some(Self::Desc),
            _ => None,
        }
    }

    pub fn sql(self) -> &'static str {
        match self {
            Self::Asc => "ASC",
            Self::Desc => "DESC",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StartScanResponse {
    pub task_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CancelScanResponse {
    pub task_id: String,
    pub accepted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StartSemanticResponse {
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SemanticTaskResponse {
    pub job_id: String,
    pub accepted: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SemanticProgress {
    pub job_id: String,
    pub library_id: i64,
    pub status: String,
    pub total: u64,
    pub processed: u64,
    pub completed: u64,
    pub failed: u64,
    pub skipped: u64,
    pub current_asset_id: Option<i64>,
    pub current_path: Option<String>,
    pub execution_backend: Option<String>,
    pub model_name: String,
    pub model_version: String,
    pub error: Option<String>,
    #[serde(default)]
    pub requested_batch_size: Option<usize>,
    #[serde(default)]
    pub actual_batch_size: Option<usize>,
    #[serde(default)]
    pub batch_reduction_reason: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct ScanPerformance {
    pub discovery_us: u64,
    pub ownership_lookup_us: u64,
    pub metadata_lookup_us: u64,
    pub file_metadata_us: u64,
    pub existing_asset_lookup_us: u64,
    pub cache_probe_us: u64,
    pub fingerprint_us: u64,
    pub image_processing_us: u64,
    pub exif_us: u64,
    pub source_dimension_us: u64,
    pub decode_us: u64,
    pub source_decode_us: u64,
    pub thumbnail_decode_us: u64,
    pub resize_us: u64,
    pub feature_analysis_us: u64,
    pub thumbnail_write_us: u64,
    pub database_write_us: u64,
    pub processed_files: u64,
    pub skipped_files: u64,
    pub cold_files: u64,
    pub reanalyzed_files: u64,
    pub failed_files: u64,
}

#[cfg(test)]
mod scan_performance_tests {
    use super::ScanPerformance;

    #[test]
    fn scan_performance_wire_names_keep_legacy_aggregate_and_default_new_fields() {
        let performance = ScanPerformance {
            metadata_lookup_us: 17,
            file_metadata_us: 5,
            existing_asset_lookup_us: 9,
            cache_probe_us: 3,
            cold_files: 2,
            reanalyzed_files: 4,
            skipped_files: 6,
            ..ScanPerformance::default()
        };
        let value = serde_json::to_value(performance).expect("serialize performance");
        assert_eq!(value["metadataLookupUs"], 17);
        assert_eq!(value["fileMetadataUs"], 5);
        assert_eq!(value["existingAssetLookupUs"], 9);
        assert_eq!(value["cacheProbeUs"], 3);
        assert_eq!(value["coldFiles"], 2);
        assert_eq!(value["reanalyzedFiles"], 4);
        assert_eq!(value["skippedFiles"], 6);

        let legacy: ScanPerformance =
            serde_json::from_value(serde_json::json!({"metadataLookupUs": 11}))
                .expect("deserialize legacy payload");
        assert_eq!(legacy.metadata_lookup_us, 11);
        assert_eq!(legacy.file_metadata_us, 0);
        assert_eq!(legacy.existing_asset_lookup_us, 0);
        assert_eq!(legacy.cache_probe_us, 0);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub task_id: String,
    pub library_id: Option<i64>,
    pub status: String,
    pub stage: String,
    pub discovered: u64,
    pub processed: u64,
    pub succeeded: u64,
    pub failed: u64,
    pub skipped: u64,
    pub missing: u64,
    pub current_path: Option<String>,
    pub error: Option<String>,
    pub performance: ScanPerformance,
}

impl ScanProgress {
    pub fn starting(task_id: impl Into<String>) -> Self {
        Self {
            task_id: task_id.into(),
            library_id: None,
            status: "running".into(),
            stage: "preparing".into(),
            discovered: 0,
            processed: 0,
            succeeded: 0,
            failed: 0,
            skipped: 0,
            missing: 0,
            current_path: None,
            error: None,
            performance: ScanPerformance::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    pub task_id: String,
    pub library_id: i64,
    pub status: String,
    pub discovered: u64,
    pub processed: u64,
    pub succeeded: u64,
    pub failed: u64,
    pub skipped: u64,
    pub missing: u64,
    pub performance: ScanPerformance,
}

#[derive(Debug, Clone)]
pub struct FileSnapshot {
    pub absolute_path: String,
    pub relative_path: String,
    pub file_name: String,
    pub extension: String,
    pub file_size: i64,
    pub modified_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExistingAssetSnapshot {
    pub id: i64,
    pub file_size: i64,
    pub modified_at: i64,
    pub analysis_status: String,
    pub analysis_algorithm_version: Option<String>,
    pub thumbnail_status: Option<String>,
    pub cache_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BasicImageFeatures {
    pub brightness_mean: f64,
    pub brightness_median: f64,
    pub brightness_low_percentile: f64,
    pub brightness_high_percentile: f64,
    pub shadow_ratio: f64,
    pub highlight_ratio: f64,
    pub contrast: f64,
    pub dynamic_range: f64,
    pub tone_label: String,
    pub exposure_label: String,
    pub contrast_label: String,
    pub saturation_mean: f64,
    pub saturation_median: f64,
    pub chroma_mean: f64,
    pub dominant_color_rgb: String,
    pub dominant_color_category: String,
    pub dominant_colors_json: String,
    pub hue_histogram_json: String,
    pub warmth_score: f64,
    pub neutral_ratio: f64,
    pub colorfulness: f64,
    pub monochrome_probability: f64,
    pub dominant_color_coverage: f64,
    pub saturation_label: String,
    pub algorithm_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ColorCandidate {
    pub rank: u8,
    pub color: String,
    pub category: String,
    pub area_coverage: f64,
    pub saliency_coverage: f64,
    pub local_contrast: f64,
    pub chroma: f64,
    pub spatial_coherence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ColorPalette {
    pub algorithm_version: String,
    pub coverage_palette: Vec<ColorCandidate>,
    pub prominent_palette: Vec<ColorCandidate>,
}

#[derive(Debug, Clone, Default)]
pub struct ExifMetadata {
    pub orientation: u32,
    pub capture_time: Option<String>,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub lens_model: Option<String>,
    pub exposure_time: Option<String>,
    pub aperture: Option<f64>,
    pub iso: Option<i64>,
    pub focal_length: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct ProcessedImage {
    pub width: u32,
    pub height: u32,
    pub exif: ExifMetadata,
    pub thumbnail_path: String,
    pub features: BasicImageFeatures,
    pub timings: ImageProcessingTimings,
}

#[derive(Debug, Clone, Default)]
pub struct ImageProcessingTimings {
    pub exif_us: u64,
    pub source_dimension_us: u64,
    pub decode_us: u64,
    pub source_decode_us: u64,
    pub thumbnail_decode_us: u64,
    pub resize_us: u64,
    pub feature_analysis_us: u64,
    pub thumbnail_write_us: u64,
}

/// The source set used to generate a read-only organization preview.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum OrganizationScope {
    #[default]
    All,
    Filtered,
    Selected,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OrganizationLevelKind {
    Year,
    Month,
    Day,
    OriginalDirectory,
    PrimarySemantic,
    Tone,
    DominantColor,
    Saturation,
}

impl OrganizationLevelKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Year => "year",
            Self::Month => "month",
            Self::Day => "day",
            Self::OriginalDirectory => "original_directory",
            Self::PrimarySemantic => "primary_semantic",
            Self::Tone => "tone",
            Self::DominantColor => "dominant_color",
            Self::Saturation => "saturation",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum OrganizationMissingFallback {
    ModificationTime,
    #[default]
    Unknown,
    Skip,
    Block,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum OrganizationConflictStrategy {
    Skip,
    #[default]
    Sequence,
    ShortHash,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationLevel {
    pub kind: OrganizationLevelKind,
    #[serde(default)]
    pub fallback: OrganizationMissingFallback,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationRules {
    #[serde(default = "organization_rules_version")]
    pub version: String,
    #[serde(default)]
    pub levels: Vec<OrganizationLevel>,
    pub template: String,
    #[serde(default = "organization_sequence_start")]
    pub sequence_start: u32,
    #[serde(default = "organization_sequence_width")]
    pub sequence_width: u8,
    #[serde(default)]
    pub missing_fallback: OrganizationMissingFallback,
    #[serde(default)]
    pub conflict_strategy: OrganizationConflictStrategy,
}

impl Default for OrganizationRules {
    fn default() -> Self {
        Self {
            version: organization_rules_version(),
            levels: vec![
                OrganizationLevel {
                    kind: OrganizationLevelKind::Year,
                    fallback: OrganizationMissingFallback::ModificationTime,
                },
                OrganizationLevel {
                    kind: OrganizationLevelKind::Month,
                    fallback: OrganizationMissingFallback::ModificationTime,
                },
                OrganizationLevel {
                    kind: OrganizationLevelKind::PrimarySemantic,
                    fallback: OrganizationMissingFallback::Unknown,
                },
            ],
            template: "{capture_time:yyyyMMdd_HHmmss}_{semantic}_{original_stem}_{sequence:0000}"
                .into(),
            sequence_start: organization_sequence_start(),
            sequence_width: organization_sequence_width(),
            missing_fallback: OrganizationMissingFallback::Unknown,
            conflict_strategy: OrganizationConflictStrategy::Sequence,
        }
    }
}

fn organization_rules_version() -> String {
    "organization-rules-v1".into()
}

fn organization_sequence_start() -> u32 {
    1
}

fn organization_sequence_width() -> u8 {
    4
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationPlanRequest {
    pub library_id: i64,
    pub target_root: String,
    #[serde(default)]
    pub scope: OrganizationScope,
    #[serde(default)]
    pub filter: AssetFilter,
    #[serde(default)]
    pub selected_asset_ids: Vec<i64>,
    #[serde(default)]
    pub rules: OrganizationRules,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OrganizationItemStatus {
    Ready,
    Warning,
    Error,
    SkippedConflict,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OrganizationIssueSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationIssue {
    pub code: String,
    pub severity: OrganizationIssueSeverity,
    pub source_path: Option<String>,
    pub target_path: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationPlanItem {
    pub ordinal: u32,
    pub asset_id: i64,
    pub source_path: String,
    pub source_relative_path: String,
    pub source_fingerprint: String,
    pub target_relative_path: String,
    pub target_path: String,
    pub file_size: u64,
    pub status: OrganizationItemStatus,
    pub variables: std::collections::BTreeMap<String, String>,
    pub issues: Vec<OrganizationIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationTreeNode {
    pub name: String,
    pub relative_path: String,
    pub file_count: u64,
    pub byte_count: u64,
    pub children: Vec<OrganizationTreeNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationPlanSummary {
    pub plan_id: String,
    pub library_id: i64,
    pub source_root: String,
    pub target_root: String,
    pub scope: OrganizationScope,
    pub item_count: u64,
    pub conflict_count: u64,
    pub error_count: u64,
    pub warning_count: u64,
    pub estimated_bytes: u64,
    pub target_available_bytes: Option<u64>,
    pub generated_at: String,
    pub status: String,
    pub source_snapshot: String,
    pub rules: OrganizationRules,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationPlan {
    pub summary: OrganizationPlanSummary,
    pub items: Vec<OrganizationPlanItem>,
    pub tree: OrganizationTreeNode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationPlanRecord {
    pub plan_id: String,
    pub library_id: i64,
    pub target_root: String,
    pub scope: OrganizationScope,
    pub rules: OrganizationRules,
    pub summary: OrganizationPlanSummary,
    pub created_at: String,
    pub updated_at: String,
}

/// Query scope uses the complete v2 query and deliberately ignores its browse
/// page. Explicit IDs are globally unique within the local catalog.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum OrganizationPlanScopeV2 {
    Query { query: Box<AssetQuery> },
    ExplicitAssets { asset_ids: Vec<i64> },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CopyExportLayout {
    #[default]
    PreserveOriginal,
    CaptureYear,
    CaptureYearMonth,
    CaptureYearMonthDay,
    /// Every file directly in the new folder, with no subdirectories.
    Flat,
    /// One folder per source library, original folders kept inside it.
    LibraryFolder,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CopyExportConflictPolicy {
    #[default]
    Block,
    Skip,
    Sequence,
    ShortHash,
}

/// What to do when a photo has no EXIF capture time.
///
/// The two `filename_*` variants recover a timestamp that the file name itself
/// carries (WeChat `mmexport<ms>`, `IMG_YYYYMMDD_HHMMSS`, ...). The recovered
/// time is always reported as `filename` provenance and never written back to
/// the catalog.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum MissingCaptureTimePolicy {
    /// EXIF, then the file name, otherwise the `未知日期` folder.
    #[default]
    FilenameThenUnknownFolder,
    /// EXIF, then the file name, otherwise the original folders.
    FilenameThenPreserveOriginalFolders,
    /// EXIF only; anything else goes to the `未知日期` folder.
    UnknownFolder,
    /// EXIF only; anything else keeps its original folders.
    PreserveOriginalFolders,
    /// EXIF, then the file name, then the file modification time.
    ModifiedTime,
    Skip,
    Block,
}

impl MissingCaptureTimePolicy {
    /// Whether a timestamp embedded in the file name may be used.
    pub fn allows_filename_time(self) -> bool {
        matches!(
            self,
            Self::FilenameThenUnknownFolder
                | Self::FilenameThenPreserveOriginalFolders
                | Self::ModifiedTime
        )
    }

    /// Whether the file modification time may be used as a last resort.
    pub fn allows_modified_time(self) -> bool {
        matches!(self, Self::ModifiedTime)
    }
}

/// Where the time used for folders and file names came from.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CopyTimeSource {
    Exif,
    Filename,
    Modified,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CopyExportRules {
    pub version: String,
    #[serde(default)]
    pub layout: CopyExportLayout,
    #[serde(default)]
    pub conflict_policy: CopyExportConflictPolicy,
    #[serde(default)]
    pub missing_capture_time_policy: MissingCaptureTimePolicy,
    /// Prefix files whose time stays unknown when the layout is flat, where no
    /// `未知日期` folder can carry the information.
    #[serde(default = "default_true")]
    pub mark_unknown_time_in_flat: bool,
    #[serde(default)]
    pub file_name: CopyExportFileNameRules,
}

fn default_true() -> bool {
    true
}

/// One pickable piece of a generated file name. The UI never shows raw
/// template syntax; it appends and reorders these named segments.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CopyExportNameSegment {
    CaptureDate,
    CaptureTime,
    Camera,
    Lens,
    OriginalStem,
    Sequence,
    Rating,
    Category,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CopyExportInvalidCharPolicy {
    /// Refuse the file and explain which character is not allowed.
    #[default]
    Block,
    /// Replace the offending character with an underscore.
    Replace,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CopyExportFileNameRules {
    /// Off means the original file name is kept untouched.
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub segments: Vec<CopyExportNameSegment>,
    #[serde(default = "default_date_format")]
    pub date_format: String,
    #[serde(default = "default_time_format")]
    pub time_format: String,
    #[serde(default = "default_name_separator")]
    pub separator: String,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub suffix: String,
    #[serde(default)]
    pub invalid_char_policy: CopyExportInvalidCharPolicy,
}

fn default_date_format() -> String {
    "yyyy-MM-dd".into()
}

fn default_time_format() -> String {
    "HH-mm-ss".into()
}

fn default_name_separator() -> String {
    "_".into()
}

impl Default for CopyExportFileNameRules {
    fn default() -> Self {
        Self {
            enabled: false,
            segments: vec![
                CopyExportNameSegment::CaptureDate,
                CopyExportNameSegment::CaptureTime,
                CopyExportNameSegment::OriginalStem,
            ],
            date_format: default_date_format(),
            time_format: default_time_format(),
            separator: default_name_separator(),
            prefix: String::new(),
            suffix: String::new(),
            invalid_char_policy: CopyExportInvalidCharPolicy::Block,
        }
    }
}

/// A user-saved naming recipe. Presets are created by the user, never shipped
/// with the app, and only carry the naming rules.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CopyExportNamePreset {
    pub id: String,
    pub name: String,
    pub file_name: CopyExportFileNameRules,
}

impl Default for CopyExportRules {
    fn default() -> Self {
        Self {
            version: "copy-export-rules-v2".into(),
            layout: CopyExportLayout::PreserveOriginal,
            conflict_policy: CopyExportConflictPolicy::Block,
            missing_capture_time_policy: MissingCaptureTimePolicy::FilenameThenUnknownFolder,
            mark_unknown_time_in_flat: true,
            file_name: CopyExportFileNameRules::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationTargetV2 {
    pub parent_grant_id: String,
    pub child_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CreateOrganizationPlanV2Request {
    pub scope: OrganizationPlanScopeV2,
    pub target: OrganizationTargetV2,
    #[serde(default)]
    pub rules: CopyExportRules,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TargetParentGrantResponse {
    pub grant_id: String,
    pub display_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CopyPlanItemStatus {
    Ready,
    Blocked,
    Skipped,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CopyPlanStatus {
    Ready,
    Blocked,
    Stale,
    Consumed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CopyPlanIssue {
    pub code: String,
    pub detail: String,
    pub asset_id: Option<i64>,
    pub source_path: Option<String>,
    pub target_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationPlanItemV2 {
    pub ordinal: u32,
    pub asset_id: i64,
    pub library_id: i64,
    pub source_root_path: String,
    #[serde(default, skip_serializing)]
    pub source_root_identity: Option<DurableFileIdentity>,
    pub source_path: String,
    pub source_relative_path: String,
    #[serde(default, skip_serializing)]
    pub source_file_identity: Option<DurableFileIdentity>,
    pub source_fingerprint_blake3: String,
    pub source_size: u64,
    pub source_modified_at: i64,
    /// Raw filesystem timestamp from the same metadata handle as `source_file_identity`.
    /// The catalog timestamp above is Unix milliseconds and must never be used
    /// where the file-operation service expects a platform-native timestamp.
    #[serde(default, skip_serializing)]
    pub source_modified_filetime: u64,
    pub capture_time: Option<String>,
    pub classification_revision: i64,
    pub target_relative_path: String,
    pub target_path: String,
    pub status: CopyPlanItemStatus,
    pub issues: Vec<CopyPlanIssue>,
    /// Origin of the time used for folders and file names.
    #[serde(default)]
    pub time_source: CopyTimeSource,
    /// The resolved time in `YYYY-MM-DDTHH:MM:SS` local form, when known.
    #[serde(default)]
    pub effective_time: Option<String>,
    /// File name inside the target folder, so the UI can show old → new.
    #[serde(default)]
    pub target_file_name: String,
    /// Values used by the naming segments, kept for the preview and the
    /// manifest so a rename can be audited without reopening the sources.
    #[serde(default)]
    pub camera_model: Option<String>,
    #[serde(default)]
    pub lens_model: Option<String>,
    #[serde(default)]
    pub rating: i64,
    #[serde(default)]
    pub category: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationPlanSummaryV2 {
    pub plan_id: String,
    pub revision: String,
    pub status: CopyPlanStatus,
    pub scope: OrganizationPlanScopeV2,
    pub target_root: String,
    pub matched_count: u64,
    pub eligible_count: u64,
    pub skipped_count: u64,
    pub blocked_count: u64,
    pub estimated_bytes: u64,
    pub issues: Vec<CopyPlanIssue>,
    pub snapshot_blake3: String,
    pub created_at: String,
    pub rules: CopyExportRules,
    pub tree: OrganizationTreeNode,
    /// Items whose time came from the file name, the modification time, or
    /// stayed unknown. The UI shows these counts next to the preview.
    #[serde(default)]
    pub filename_time_count: u64,
    #[serde(default)]
    pub modified_time_count: u64,
    #[serde(default)]
    pub unknown_time_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationPlanV2 {
    pub summary: OrganizationPlanSummaryV2,
    pub items: Vec<OrganizationPlanItemV2>,
    pub item_total: u64,
    pub item_page: u32,
    pub item_page_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecentOrganizationPlanV2 {
    pub plan_id: String,
    pub revision: String,
    pub status: CopyPlanStatus,
    pub target_root: String,
    pub matched_count: u64,
    pub eligible_count: u64,
    pub blocked_count: u64,
    pub created_at: String,
}

#[cfg(test)]
mod organization_v2_contract_tests {
    use super::{AssetQuery, OrganizationPlanScopeV2};

    #[test]
    fn organization_scope_uses_camel_case_asset_ids_and_keeps_query_v2() {
        let ids = OrganizationPlanScopeV2::ExplicitAssets {
            asset_ids: vec![7, 11],
        };
        let value = serde_json::to_value(ids).expect("scope serializes");
        assert_eq!(value["kind"], "explicit_assets");
        assert_eq!(value["assetIds"], serde_json::json!([7, 11]));
        assert!(value.get("asset_ids").is_none());

        let query: AssetQuery = serde_json::from_value(serde_json::json!({
            "version": 2,
            "root": {"kind":"favorites"},
            "includeDescendants": true,
            "filter": {},
            "sort": "file_name",
            "direction": "asc",
            "page": 1,
            "pageSize": 120
        }))
        .expect("existing query v2 must remain accepted");
        let scope = OrganizationPlanScopeV2::Query {
            query: Box::new(query),
        };
        let serialized = serde_json::to_value(scope).expect("scope serializes");
        assert_eq!(serialized["kind"], "query");
        assert_eq!(serialized["query"]["version"], 2);
        assert_eq!(serialized["query"]["root"]["kind"], "favorites");
    }
}
