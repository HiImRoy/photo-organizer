//! File-name rendering for copy export.
//!
//! The UI collects a few named segments (date, time, camera, original name,
//! ...) plus a separator and optional prefix/suffix. This module turns that
//! into a concrete name. Nothing here accepts arbitrary user templates: every
//! format token is whitelisted so the output stays predictable.

use chrono::{Datelike, NaiveDateTime, Timelike};

use crate::copy_export_time::ResolvedTime;
use crate::models::{
    AssetListItem, CopyExportFileNameRules, CopyExportInvalidCharPolicy, CopyExportNameSegment,
};

/// Leaves room for the extension, a conflict suffix and the parent folder
/// inside the 255-unit single-segment limit.
const MAX_STEM_UTF16_UNITS: usize = 200;
const MAX_AFFIX_LEN: usize = 60;

pub const DATE_FORMATS: &[&str] = &["yyyy-MM-dd", "yyyy.MM.dd", "yyyyMMdd", "yyyy年M月d日"];
pub const TIME_FORMATS: &[&str] = &["HH-mm-ss", "HHmmss", "HH点mm分"];
pub const NAME_SEPARATORS: &[&str] = &["_", "-", " ", "", "."];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamingError {
    InvalidCharacter(char),
    ReservedName(String),
    TooLong(usize),
    Empty,
}

impl NamingError {
    /// Chinese explanation shown on the blocked file row.
    pub fn user_detail(&self) -> String {
        match self {
            Self::InvalidCharacter(character) => format!(
                "生成的文件名包含 Windows 不允许的字符“{character}”；请删除该字符，或把“非法字符”改为替换。"
            ),
            Self::ReservedName(name) => {
                format!("生成的文件名“{name}”是 Windows 保留名称；请调整前缀或分段。")
            }
            Self::TooLong(length) => format!(
                "生成的文件名有 {length} 个字符，超过 {MAX_STEM_UTF16_UNITS} 的上限；请减少分段或缩短前缀。"
            ),
            Self::Empty => "生成的命名为空；请至少保留一个分段。".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedName {
    /// Final name including the original extension.
    pub file_name: String,
    pub stem: String,
    /// Characters the replace policy rewrote.
    pub replaced_characters: usize,
}

/// Reject rules the UI could not have produced, instead of silently repairing
/// them. Called before a plan is built so a bad saved preset gives a readable
/// error rather than a surprise rename.
pub fn validate_rules(rules: &CopyExportFileNameRules) -> Result<(), String> {
    if !DATE_FORMATS.contains(&rules.date_format.as_str()) {
        return Err(format!(
            "日期格式“{}”不受支持；可选：{}。",
            rules.date_format,
            DATE_FORMATS.join("、")
        ));
    }
    if !TIME_FORMATS.contains(&rules.time_format.as_str()) {
        return Err(format!(
            "时间格式“{}”不受支持；可选：{}。",
            rules.time_format,
            TIME_FORMATS.join("、")
        ));
    }
    if !NAME_SEPARATORS.contains(&rules.separator.as_str()) {
        return Err(format!(
            "连接符“{}”不受支持；可选：下划线、连字符、空格、点或无。",
            rules.separator
        ));
    }
    for (label, value) in [("前缀", &rules.prefix), ("后缀", &rules.suffix)] {
        if value.chars().count() > MAX_AFFIX_LEN {
            return Err(format!("{label}最多 {MAX_AFFIX_LEN} 个字符。"));
        }
        if let Some(character) = value.chars().find(|character| is_invalid(*character)) {
            return Err(format!(
                "{label}包含 Windows 不允许的字符“{character}”；请删除该字符。"
            ));
        }
    }
    Ok(())
}

/// Render the target name, keeping the original extension verbatim.
pub fn render_file_name(
    rules: &CopyExportFileNameRules,
    asset: &AssetListItem,
    ordinal: u32,
    resolved: &ResolvedTime,
) -> Result<RenderedName, NamingError> {
    let original_stem = file_stem(&asset.file_name);
    if !rules.enabled || rules.segments.is_empty() {
        return Ok(RenderedName {
            file_name: asset.file_name.clone(),
            stem: original_stem,
            replaced_characters: 0,
        });
    }

    let mut parts = Vec::new();
    for segment in &rules.segments {
        if let Some(value) =
            segment_value(*segment, rules, asset, ordinal, resolved, &original_stem)
        {
            let value = value.trim().to_string();
            if !value.is_empty() {
                parts.push(value);
            }
        }
    }
    let joined = parts.join(&rules.separator);
    let raw = format!("{}{}{}", rules.prefix, joined, rules.suffix);
    let mut replaced = 0_usize;
    let mut stem = String::with_capacity(raw.len());
    for character in raw.chars() {
        if is_invalid(character) {
            match rules.invalid_char_policy {
                CopyExportInvalidCharPolicy::Block => {
                    return Err(NamingError::InvalidCharacter(character));
                }
                CopyExportInvalidCharPolicy::Replace => {
                    replaced += 1;
                    stem.push('_');
                }
            }
        } else {
            stem.push(character);
        }
    }
    let stem = stem.trim_end_matches([' ', '.']).to_string();
    if stem.is_empty() {
        return Ok(RenderedName {
            file_name: asset.file_name.clone(),
            stem: original_stem,
            replaced_characters: replaced,
        });
    }
    if is_reserved(&stem) {
        return Err(NamingError::ReservedName(stem));
    }
    if stem.encode_utf16().count() > MAX_STEM_UTF16_UNITS {
        return Err(NamingError::TooLong(stem.encode_utf16().count()));
    }
    let extension = asset.extension.trim_start_matches('.');
    let file_name = if extension.is_empty() {
        stem.clone()
    } else {
        format!("{stem}.{extension}")
    };
    Ok(RenderedName {
        file_name,
        stem,
        replaced_characters: replaced,
    })
}

fn segment_value(
    segment: CopyExportNameSegment,
    rules: &CopyExportFileNameRules,
    asset: &AssetListItem,
    ordinal: u32,
    resolved: &ResolvedTime,
    original_stem: &str,
) -> Option<String> {
    match segment {
        CopyExportNameSegment::CaptureDate => resolved
            .naive
            .map(|time| format_date(time, &rules.date_format)),
        CopyExportNameSegment::CaptureTime => resolved
            .naive
            .map(|time| format_time(time, &rules.time_format)),
        CopyExportNameSegment::Camera => asset
            .camera_model
            .clone()
            .or_else(|| asset.camera_make.clone()),
        CopyExportNameSegment::Lens => asset.lens_model.clone(),
        CopyExportNameSegment::OriginalStem => Some(original_stem.to_string()),
        CopyExportNameSegment::Sequence => Some(ordinal.to_string()),
        CopyExportNameSegment::Rating => (asset.rating > 0).then(|| format!("{}星", asset.rating)),
        CopyExportNameSegment::Category => asset.classification.primary_category.effective.clone(),
    }
}

pub fn format_date(value: NaiveDateTime, pattern: &str) -> String {
    match pattern {
        "yyyy.MM.dd" => format!(
            "{:04}.{:02}.{:02}",
            value.year(),
            value.month(),
            value.day()
        ),
        "yyyyMMdd" => format!("{:04}{:02}{:02}", value.year(), value.month(), value.day()),
        "yyyy年M月d日" => format!("{}年{}月{}日", value.year(), value.month(), value.day()),
        _ => format!(
            "{:04}-{:02}-{:02}",
            value.year(),
            value.month(),
            value.day()
        ),
    }
}

pub fn format_time(value: NaiveDateTime, pattern: &str) -> String {
    match pattern {
        "HHmmss" => format!(
            "{:02}{:02}{:02}",
            value.hour(),
            value.minute(),
            value.second()
        ),
        "HH点mm分" => format!("{:02}点{:02}分", value.hour(), value.minute()),
        _ => format!(
            "{:02}-{:02}-{:02}",
            value.hour(),
            value.minute(),
            value.second()
        ),
    }
}

pub fn file_stem(file_name: &str) -> String {
    match file_name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && !extension.is_empty() => stem.to_string(),
        _ => file_name.to_string(),
    }
}

fn is_invalid(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
        )
}

fn is_reserved(stem: &str) -> bool {
    let base = stem
        .split('.')
        .next()
        .unwrap_or(stem)
        .trim()
        .to_ascii_uppercase();
    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit()
            && base.as_bytes()[3] != b'0')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classification::EffectiveClassification;
    use crate::copy_export_time::ResolvedTime;
    use crate::models::CopyTimeSource;

    fn asset(file_name: &str, extension: &str) -> AssetListItem {
        AssetListItem {
            id: 1,
            library_id: 1,
            absolute_path: format!("C:/图库/{file_name}"),
            relative_path: file_name.to_string(),
            file_name: file_name.to_string(),
            extension: extension.to_string(),
            file_size: 10,
            modified_at: 0,
            width: None,
            height: None,
            orientation: None,
            capture_time: None,
            camera_make: Some("SONY".into()),
            camera_model: Some("ILCE-7C".into()),
            lens_model: Some("FE 35mm F1.8".into()),
            exposure_time: None,
            aperture: None,
            iso: None,
            focal_length: None,
            file_status: "present".into(),
            scan_status: "succeeded".into(),
            analysis_status: "succeeded".into(),
            error_message: None,
            thumbnail_available: true,
            brightness: None,
            contrast: None,
            tone_label: None,
            saturation: None,
            chroma: None,
            saturation_label: None,
            dominant_color: None,
            dominant_color_category: None,
            color_palette: None,
            neutral_ratio: None,
            dominant_color_coverage: None,
            semantic_status: "succeeded".into(),
            semantic_error: None,
            semantic_analyzed_at: None,
            rating: 4,
            color_label: None,
            is_favorite: false,
            semantic_labels: Vec::new(),
            classification: EffectiveClassification::default(),
        }
    }

    fn resolved(text: &str) -> ResolvedTime {
        ResolvedTime {
            naive: Some(
                NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S").expect("valid time"),
            ),
            source: CopyTimeSource::Exif,
        }
    }

    fn rules(segments: Vec<CopyExportNameSegment>) -> CopyExportFileNameRules {
        CopyExportFileNameRules {
            enabled: true,
            segments,
            ..CopyExportFileNameRules::default()
        }
    }

    #[test]
    fn disabled_rules_keep_the_original_name() {
        let rendered = render_file_name(
            &CopyExportFileNameRules::default(),
            &asset("IMG_001.jpg", "jpg"),
            1,
            &resolved("2024-05-01T14:32:08"),
        )
        .expect("original name is always valid");
        assert_eq!(rendered.file_name, "IMG_001.jpg");
    }

    #[test]
    fn date_time_and_original_stem_join_with_the_separator() {
        let rendered = render_file_name(
            &rules(vec![
                CopyExportNameSegment::CaptureDate,
                CopyExportNameSegment::CaptureTime,
                CopyExportNameSegment::OriginalStem,
            ]),
            &asset("IMG_001.jpg", "jpg"),
            1,
            &resolved("2024-05-01T14:32:08"),
        )
        .expect("renders");
        assert_eq!(rendered.file_name, "2024-05-01_14-32-08_IMG_001.jpg");
    }

    #[test]
    fn formats_are_whitelisted_and_still_human_readable() {
        let mut rules = rules(vec![CopyExportNameSegment::CaptureDate]);
        rules.date_format = "yyyy年M月d日".into();
        assert_eq!(
            render_file_name(
                &rules,
                &asset("a.jpg", "jpg"),
                1,
                &resolved("2024-05-01T00:00:00")
            )
            .unwrap()
            .file_name,
            "2024年5月1日.jpg"
        );
        rules.date_format = "yyyyMMdd".into();
        assert_eq!(
            render_file_name(
                &rules,
                &asset("a.jpg", "jpg"),
                1,
                &resolved("2024-05-01T00:00:00")
            )
            .unwrap()
            .file_name,
            "20240501.jpg"
        );
        rules.date_format = "yyyy-MM-dd'T'HH".into();
        assert!(validate_rules(&rules).is_err());
    }

    #[test]
    fn missing_segment_values_are_skipped_without_double_separators() {
        let mut rules = rules(vec![
            CopyExportNameSegment::CaptureDate,
            CopyExportNameSegment::Lens,
            CopyExportNameSegment::OriginalStem,
        ]);
        rules.separator = "_".into();
        let mut no_lens = asset("IMG_001.jpg", "jpg");
        no_lens.lens_model = None;
        let rendered = render_file_name(&rules, &no_lens, 1, &resolved("2024-05-01T00:00:00"))
            .expect("renders");
        assert_eq!(rendered.file_name, "2024-05-01_IMG_001.jpg");
    }

    #[test]
    fn unknown_time_drops_the_date_segments_and_keeps_the_original_stem() {
        let rendered = render_file_name(
            &rules(vec![
                CopyExportNameSegment::CaptureDate,
                CopyExportNameSegment::OriginalStem,
            ]),
            &asset("mmexport1769269415044.jpg", "jpg"),
            1,
            &ResolvedTime {
                naive: None,
                source: CopyTimeSource::Unknown,
            },
        )
        .expect("renders");
        assert_eq!(rendered.file_name, "mmexport1769269415044.jpg");
    }

    #[test]
    fn illegal_characters_block_by_default_and_can_be_replaced() {
        let mut rules = rules(vec![CopyExportNameSegment::OriginalStem]);
        rules.prefix = "a:b".into();
        assert_eq!(
            render_file_name(
                &rules,
                &asset("IMG_001.jpg", "jpg"),
                1,
                &resolved("2024-05-01T00:00:00")
            ),
            Err(NamingError::InvalidCharacter(':'))
        );
        rules.invalid_char_policy = CopyExportInvalidCharPolicy::Replace;
        let rendered = render_file_name(
            &rules,
            &asset("IMG_001.jpg", "jpg"),
            1,
            &resolved("2024-05-01T00:00:00"),
        )
        .expect("replaces");
        assert_eq!(rendered.file_name, "a_bIMG_001.jpg");
        assert_eq!(rendered.replaced_characters, 1);
    }

    #[test]
    fn reserved_names_and_overlong_stems_are_rejected() {
        let mut rules = rules(vec![CopyExportNameSegment::OriginalStem]);
        rules.prefix = String::new();
        rules.separator = String::new();
        assert!(matches!(
            render_file_name(
                &rules,
                &asset("CON.jpg", "jpg"),
                1,
                &resolved("2024-05-01T00:00:00")
            ),
            Err(NamingError::ReservedName(_))
        ));

        rules.prefix = "a".repeat(MAX_AFFIX_LEN);
        let long = asset(&format!("{}.jpg", "b".repeat(180)), "jpg");
        assert!(matches!(
            render_file_name(&rules, &long, 1, &resolved("2024-05-01T00:00:00")),
            Err(NamingError::TooLong(_))
        ));
    }

    #[test]
    fn sequence_rating_and_camera_segments_render_expected_text() {
        let rendered = render_file_name(
            &rules(vec![
                CopyExportNameSegment::Camera,
                CopyExportNameSegment::Rating,
                CopyExportNameSegment::Sequence,
            ]),
            &asset("IMG_001.jpg", "jpg"),
            7,
            &resolved("2024-05-01T00:00:00"),
        )
        .expect("renders");
        assert_eq!(rendered.file_name, "ILCE-7C_4星_7.jpg");
    }
}
