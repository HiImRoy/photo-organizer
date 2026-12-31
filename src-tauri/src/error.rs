use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("catalog initialization is still in progress")]
    CatalogInitializing,
    #[error("catalog initialization failed: {0}")]
    CatalogInitializationFailed(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("image decode error: {0}")]
    Image(#[from] image::ImageError),
    #[error("directory traversal error: {0}")]
    WalkDir(#[from] walkdir::Error),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("the selected path is not a readable directory: {0}")]
    InvalidRoot(PathBuf),
    #[error("record not found: {0}")]
    NotFound(String),
    #[error("operation cancelled")]
    Cancelled,
    #[error("security boundary rejected path: {0}")]
    UnsafePath(PathBuf),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    /// Failure that already carries a complete user-facing explanation.
    /// `Display` stays terse and English for logs; `ipc_message` renders the
    /// Chinese title, reason and suggestion for the UI.
    #[error("{code}: {reason}")]
    UserFacing {
        code: String,
        title: String,
        reason: String,
        suggestion: String,
    },
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn user_facing(
        code: impl Into<String>,
        title: impl Into<String>,
        reason: impl Into<String>,
        suggestion: impl Into<String>,
    ) -> Self {
        Self::UserFacing {
            code: code.into(),
            title: title.into(),
            reason: reason.into(),
            suggestion: suggestion.into(),
        }
    }

    /// Structured payload for the UI. The frontend renders `title`,
    /// `reason` and `suggestion`; `detail` keeps the original English text for
    /// the tooltip and for bug reports.
    pub fn ipc_message(&self) -> String {
        let (code, title, reason, suggestion) = match self {
            Self::UserFacing {
                code,
                title,
                reason,
                suggestion,
            } => (
                code.clone(),
                title.clone(),
                reason.clone(),
                suggestion.clone(),
            ),
            Self::UnsafePath(path) => (
                "unsafe_path".to_string(),
                "路径未通过安全检查".to_string(),
                format!("位置 {} 不在允许的范围内。", display_path(path)),
                "请选择图库和应用数据目录之外的位置，然后重试。".to_string(),
            ),
            Self::InvalidRoot(path) => (
                "invalid_root".to_string(),
                "目录不可用".to_string(),
                format!("{} 不是可读取的文件夹。", display_path(path)),
                "请确认该文件夹存在且当前账户有读取权限。".to_string(),
            ),
            Self::NotFound(what) => (
                "not_found".to_string(),
                "找不到所需记录".to_string(),
                format!("{what} 已不存在。"),
                "请刷新列表后重新选择。".to_string(),
            ),
            Self::Cancelled => (
                "cancelled".to_string(),
                "操作已取消".to_string(),
                "操作在完成前被取消。".to_string(),
                String::new(),
            ),
            Self::CatalogInitializing => (
                "catalog_initializing".to_string(),
                "图库仍在初始化".to_string(),
                "图库数据库还没有准备完成。".to_string(),
                "请等待几秒后重试。".to_string(),
            ),
            Self::CatalogInitializationFailed(detail) => (
                "catalog_initialization_failed".to_string(),
                "图库初始化失败".to_string(),
                detail.clone(),
                "请重启应用；若仍然失败，请查看日志。".to_string(),
            ),
            Self::InvalidArgument(detail) => (
                "invalid_argument".to_string(),
                "设置无效".to_string(),
                detail.clone(),
                "请调整设置后重试。".to_string(),
            ),
            other => (
                "internal".to_string(),
                "操作失败".to_string(),
                other.to_string(),
                "请重试；若反复出现，请查看日志。".to_string(),
            ),
        };
        serde_json::json!({
            "kind": "user_facing",
            "code": code,
            "title": title,
            "reason": reason,
            "suggestion": suggestion,
            "detail": self.to_string(),
        })
        .to_string()
    }
}

/// Render a path for people: drop the Windows extended-length prefix and show
/// a plain `\\server\share` form for UNC paths.
pub fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy().into_owned();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return rest.to_string();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_path_strips_extended_length_prefixes() {
        assert_eq!(
            display_path(Path::new(r"\\?\S:\照片筛选\结果")),
            r"S:\照片筛选\结果"
        );
        assert_eq!(
            display_path(Path::new(r"\\?\UNC\nas\share\photos")),
            r"\\nas\share\photos"
        );
        assert_eq!(display_path(Path::new(r"D:\plain")), r"D:\plain");
    }

    #[test]
    fn user_facing_errors_keep_english_display_and_structured_payload() {
        let error = AppError::user_facing("target_overlaps_library", "标题", "原因", "建议");
        assert_eq!(error.to_string(), "target_overlaps_library: 原因");
        let payload: serde_json::Value = serde_json::from_str(&error.ipc_message()).unwrap();
        assert_eq!(payload["kind"], "user_facing");
        assert_eq!(payload["code"], "target_overlaps_library");
        assert_eq!(payload["title"], "标题");
        assert_eq!(payload["reason"], "原因");
        assert_eq!(payload["suggestion"], "建议");
        assert_eq!(payload["detail"], "target_overlaps_library: 原因");
    }

    #[test]
    fn unsafe_path_payload_is_readable_and_keeps_detail() {
        let error = AppError::UnsafePath(PathBuf::from(r"\\?\S:\照片筛选\结果\整理结果"));
        let payload: serde_json::Value = serde_json::from_str(&error.ipc_message()).unwrap();
        assert_eq!(payload["title"], "路径未通过安全检查");
        assert_eq!(
            payload["reason"],
            r"位置 S:\照片筛选\结果\整理结果 不在允许的范围内。"
        );
        assert!(
            payload["detail"]
                .as_str()
                .unwrap()
                .starts_with("security boundary rejected path:")
        );
    }
}
