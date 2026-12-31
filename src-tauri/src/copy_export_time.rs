//! Time resolution for copy-export folders and file names.
//!
//! EXIF capture time is the only authoritative source. When it is missing,
//! some file names still carry the moment the file was saved or exported
//! (WeChat `mmexport<unix ms>`, `IMG_20240501_143208`, `PXL_...`, ...). Those
//! are recovered only when the chosen policy allows it, are always reported as
//! `filename` provenance, and are never written back to the catalog.

use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};

use crate::models::{CopyTimeSource, MissingCaptureTimePolicy};

/// Folder used when a photo has no usable time and the layout has folders.
pub const UNKNOWN_FOLDER: &str = "未知日期";
/// File-name prefix used when the layout is flat and the time stays unknown.
pub const UNKNOWN_FLAT_PREFIX: &str = "未知时间_";

const MIN_YEAR: i32 = 1990;
const MAX_YEAR: i32 = 2100;

/// Prefixes whose trailing digits are a timestamp rather than a counter.
const TIMESTAMP_PREFIXES: &[&str] = &[
    "img",
    "pxl",
    "vid",
    "dsc",
    "mvimg",
    "mmexport",
    "screenshot",
    "screen",
    "photo",
    "image",
    "wx_camera",
    "received",
    "save",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedTime {
    pub naive: Option<NaiveDateTime>,
    pub source: CopyTimeSource,
}

impl ResolvedTime {
    pub fn is_known(&self) -> bool {
        self.naive.is_some()
    }

    /// `YYYY-MM-DDTHH:MM:SS` for the UI, the manifest and file names.
    pub fn text(&self) -> Option<String> {
        self.naive
            .map(|value| value.format("%Y-%m-%dT%H:%M:%S").to_string())
    }
}

/// Resolve the time used for folders and file names, following the policy's
/// allowed sources in order: EXIF, file name, file modification time.
pub fn resolve_time(
    capture_time: Option<&str>,
    file_name: &str,
    modified_at_unix_ms: i64,
    policy: MissingCaptureTimePolicy,
) -> ResolvedTime {
    if let Some(parsed) = capture_time.and_then(parse_capture_time) {
        return ResolvedTime {
            naive: Some(parsed),
            source: CopyTimeSource::Exif,
        };
    }
    if policy.allows_filename_time()
        && let Some(parsed) = parse_file_name_time(file_name)
    {
        return ResolvedTime {
            naive: Some(parsed),
            source: CopyTimeSource::Filename,
        };
    }
    if policy.allows_modified_time()
        && let Some(parsed) = modified_time(modified_at_unix_ms)
    {
        return ResolvedTime {
            naive: Some(parsed),
            source: CopyTimeSource::Modified,
        };
    }
    ResolvedTime {
        naive: None,
        source: CopyTimeSource::Unknown,
    }
}

/// Parse the catalog's capture time. Offset-aware values keep the calendar
/// date of their own offset, exactly like the folder layout always did.
pub fn parse_capture_time(value: &str) -> Option<NaiveDateTime> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    for format in [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y:%m:%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S",
        "%Y:%m:%d %H:%M:%S",
    ] {
        if let Ok(parsed) = NaiveDateTime::parse_from_str(value, format) {
            return in_range(parsed);
        }
    }
    for format in ["%Y-%m-%d", "%Y:%m:%d"] {
        if let Ok(date) = NaiveDate::parse_from_str(value, format) {
            return date.and_hms_opt(0, 0, 0).and_then(in_range);
        }
    }
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|parsed| parsed.naive_local())
        .and_then(in_range)
}

pub fn modified_time(modified_at_unix_ms: i64) -> Option<NaiveDateTime> {
    Local
        .timestamp_millis_opt(modified_at_unix_ms)
        .single()
        .map(|value| value.naive_local())
        .and_then(in_range)
}

/// Recover a timestamp embedded in a file name, ignoring the extension.
pub fn parse_file_name_time(file_name: &str) -> Option<NaiveDateTime> {
    let stem = file_name
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(file_name);
    let groups = digit_groups(stem);
    if let Some(parsed) = epoch_millis_from_groups(&groups) {
        return Some(parsed);
    }
    let prefixed = starts_with_timestamp_prefix(stem);
    if let Some(parsed) = date_time_from_groups(stem, &groups, prefixed) {
        return Some(parsed);
    }
    None
}

fn in_range(value: NaiveDateTime) -> Option<NaiveDateTime> {
    (MIN_YEAR..=MAX_YEAR)
        .contains(&value.year())
        .then_some(value)
}

/// Digit runs with the index of their first character.
fn digit_groups(text: &str) -> Vec<(usize, &str)> {
    let mut groups = Vec::new();
    let mut start: Option<usize> = None;
    for (index, character) in text.char_indices() {
        if character.is_ascii_digit() {
            start.get_or_insert(index);
        } else if let Some(begin) = start.take() {
            groups.push((begin, &text[begin..index]));
        }
    }
    if let Some(begin) = start {
        groups.push((begin, &text[begin..]));
    }
    groups
}

/// `mmexport1769269415044.jpg` and any other standalone 13-digit run.
fn epoch_millis_from_groups(groups: &[(usize, &str)]) -> Option<NaiveDateTime> {
    groups
        .iter()
        .find(|(_, digits)| digits.len() == 13)
        .and_then(|(_, digits)| digits.parse::<i64>().ok())
        .and_then(|millis| Local.timestamp_millis_opt(millis).single())
        .map(|value| value.naive_local())
        .and_then(in_range)
}

/// `IMG_20240501_143208`, `PXL_20240501_143208123`,
/// `Screenshot_2024-05-01-14-32-08` and, for known prefixes,
/// `Screenshot_20240501`.
///
/// A plain `20240501_143208` is accepted only when the digits are the whole
/// file name, so ordinary counters such as `20240501_1` stay untouched.
fn date_time_from_groups(
    stem: &str,
    groups: &[(usize, &str)],
    prefixed: bool,
) -> Option<NaiveDateTime> {
    for window in groups.windows(2) {
        let (first_index, first) = window[0];
        let (second_index, second) = window[1];
        if first.len() != 8 || !matches!(second.len(), 6 | 9) {
            continue;
        }
        if second_index - (first_index + first.len()) > 1 {
            continue;
        }
        if !prefixed && !covers_stem(stem, first_index, second_index + second.len()) {
            continue;
        }
        let date = NaiveDate::parse_from_str(first, "%Y%m%d").ok()?;
        let time = NaiveTime::parse_from_str(&second[..6], "%H%M%S").ok()?;
        return in_range(date.and_time(time));
    }
    for window in groups.windows(6) {
        let lengths: Vec<usize> = window.iter().map(|(_, digits)| digits.len()).collect();
        if lengths != [4, 2, 2, 2, 2, 2] {
            continue;
        }
        let contiguous = window
            .windows(2)
            .all(|pair| pair[1].0 - (pair[0].0 + pair[0].1.len()) <= 1);
        if !contiguous {
            continue;
        }
        let first_index = window[0].0;
        let (last_index, last_digits) = window[5];
        if !prefixed && !covers_stem(stem, first_index, last_index + last_digits.len()) {
            continue;
        }
        let date = NaiveDate::from_ymd_opt(
            window[0].1.parse().ok()?,
            window[1].1.parse().ok()?,
            window[2].1.parse().ok()?,
        )?;
        let time = NaiveTime::from_hms_opt(
            window[3].1.parse().ok()?,
            window[4].1.parse().ok()?,
            window[5].1.parse().ok()?,
        )?;
        return in_range(date.and_time(time));
    }
    if prefixed {
        if let Some(parsed) = groups
            .iter()
            .find(|(_, digits)| digits.len() == 8)
            .and_then(|(_, digits)| NaiveDate::parse_from_str(digits, "%Y%m%d").ok())
            .and_then(|date| date.and_hms_opt(0, 0, 0))
            .and_then(in_range)
        {
            return Some(parsed);
        }
        for window in groups.windows(3) {
            let lengths: Vec<usize> = window.iter().map(|(_, digits)| digits.len()).collect();
            if lengths != [4, 2, 2] {
                continue;
            }
            let contiguous = window
                .windows(2)
                .all(|pair| pair[1].0 - (pair[0].0 + pair[0].1.len()) <= 1);
            if !contiguous {
                continue;
            }
            let date = NaiveDate::from_ymd_opt(
                window[0].1.parse().ok()?,
                window[1].1.parse().ok()?,
                window[2].1.parse().ok()?,
            )?;
            return in_range(date.and_hms_opt(0, 0, 0)?);
        }
    }
    None
}

/// True when nothing but separators surrounds the matched digits.
fn covers_stem(stem: &str, start: usize, end: usize) -> bool {
    stem[..start]
        .chars()
        .chain(stem[end..].chars())
        .all(|character| !character.is_alphanumeric())
}

fn starts_with_timestamp_prefix(stem: &str) -> bool {
    let lower = stem.to_ascii_lowercase();
    TIMESTAMP_PREFIXES
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolved(value: Option<NaiveDateTime>, source: CopyTimeSource) -> ResolvedTime {
        ResolvedTime {
            naive: value,
            source,
        }
    }

    #[test]
    fn exif_time_wins_over_the_file_name() {
        let time = resolve_time(
            Some("2023-07-03T15:35:59"),
            "mmexport1769269415044.jpg",
            1_796_554_953_427,
            MissingCaptureTimePolicy::FilenameThenUnknownFolder,
        );
        assert_eq!(time.source, CopyTimeSource::Exif);
        assert_eq!(time.text().as_deref(), Some("2023-07-03T15:35:59"));
    }

    #[test]
    fn wechat_file_names_recover_the_export_time() {
        let time = resolve_time(
            None,
            "mmexport1769269415044.jpg",
            1_796_554_953_427,
            MissingCaptureTimePolicy::FilenameThenUnknownFolder,
        );
        assert_eq!(time.source, CopyTimeSource::Filename);
        assert_eq!(time.text().as_deref(), Some("2026-01-24T23:43:35"));
    }

    #[test]
    fn camera_style_names_recover_a_timestamp() {
        assert_eq!(
            parse_file_name_time("IMG_20240501_143208.jpg").map(|value| value.to_string()),
            Some("2024-05-01 14:32:08".to_string())
        );
        assert_eq!(
            parse_file_name_time("PXL_20240501_143208123.jpg").map(|value| value.to_string()),
            Some("2024-05-01 14:32:08".to_string())
        );
        assert_eq!(
            parse_file_name_time("Screenshot_2024-05-01-14-32-08.png")
                .map(|value| value.to_string()),
            Some("2024-05-01 14:32:08".to_string())
        );
        assert_eq!(
            parse_file_name_time("Screenshot_20240501.png").map(|value| value.to_string()),
            Some("2024-05-01 00:00:00".to_string())
        );
        assert_eq!(
            parse_file_name_time("20240501_143208.jpg").map(|value| value.to_string()),
            Some("2024-05-01 14:32:08".to_string())
        );
    }

    #[test]
    fn counters_and_out_of_range_digits_are_not_times() {
        assert_eq!(parse_file_name_time("IMG_0001.jpg"), None);
        assert_eq!(parse_file_name_time("DSC_9000000000000.jpg"), None);
        assert_eq!(parse_file_name_time("photo.jpg"), None);
        assert_eq!(parse_file_name_time("20240501_1.jpg"), None);
    }

    #[test]
    fn policy_decides_which_fallbacks_are_allowed() {
        let unknown = resolve_time(
            None,
            "mmexport1769269415044.jpg",
            1_796_554_953_427,
            MissingCaptureTimePolicy::UnknownFolder,
        );
        assert_eq!(unknown, resolved(None, CopyTimeSource::Unknown));

        let modified = resolve_time(
            None,
            "photo.jpg",
            1_796_554_953_427,
            MissingCaptureTimePolicy::ModifiedTime,
        );
        assert_eq!(modified.source, CopyTimeSource::Modified);
        assert!(modified.is_known());

        let blocked = resolve_time(
            None,
            "mmexport1769269415044.jpg",
            1_796_554_953_427,
            MissingCaptureTimePolicy::Block,
        );
        assert_eq!(blocked.source, CopyTimeSource::Unknown);
    }

    #[test]
    fn capture_time_accepts_the_formats_the_catalog_stores() {
        assert_eq!(
            parse_capture_time("2023-07-03T15:35:59").map(|value| value.to_string()),
            Some("2023-07-03 15:35:59".to_string())
        );
        assert_eq!(
            parse_capture_time("2023:07:03 15:35:59").map(|value| value.to_string()),
            Some("2023-07-03 15:35:59".to_string())
        );
        assert_eq!(
            parse_capture_time("2023-07-03").map(|value| value.to_string()),
            Some("2023-07-03 00:00:00".to_string())
        );
        assert_eq!(parse_capture_time("not a time"), None);
    }
}
