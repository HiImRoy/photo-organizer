//! Crash-recoverable browsing sessions stored outside the WebView profile.
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

const MAX_SESSION_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionOpen {
    pub session: Option<Value>,
    pub writer_token: String,
    pub recovered: bool,
    pub warning: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct SessionEnvelope {
    format: u32,
    checksum: String,
    session: Value,
}

struct Writer {
    token: String,
    revision: u64,
}

pub struct PhotoSessionStore {
    directory: PathBuf,
    writers: Mutex<HashMap<String, Writer>>,
}

impl PhotoSessionStore {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            directory: data_dir.join("sessions"),
            writers: Mutex::new(HashMap::new()),
        }
    }

    pub fn open(&self, catalog_id: &str) -> AppResult<SessionOpen> {
        let catalog_id = canonical_catalog_id(catalog_id)?;
        let mut writers = self.writers.lock();
        let primary = self.directory.join(format!("{catalog_id}.json"));
        let previous = self.directory.join(format!("{catalog_id}.previous.json"));
        let current = read_snapshot(&primary, &catalog_id);
        let missing_primary = matches!(&current, Ok(None));
        let (session, recovered, warning) = match current {
            Ok(Some(session)) => (Some(session), false, None),
            Ok(None) | Err(_) => match read_snapshot(&previous, &catalog_id) {
                Ok(Some(session)) => (
                    Some(session),
                    true,
                    Some("会话文件不完整，已恢复上一份会话。".into()),
                ),
                Ok(None) if missing_primary => (None, false, None),
                _ => (
                    None,
                    false,
                    Some("无法读取已保存的会话及其备份，请检查应用数据目录。".into()),
                ),
            },
        };
        let token = Uuid::new_v4().to_string();
        writers.insert(
            catalog_id,
            Writer {
                token: token.clone(),
                revision: 0,
            },
        );
        Ok(SessionOpen {
            session,
            writer_token: token,
            recovered,
            warning,
        })
    }

    /// Returns false for a superseded writer or an out-of-order revision.
    pub fn save(
        &self,
        catalog_id: &str,
        writer_token: &str,
        revision: u64,
        session: Value,
    ) -> AppResult<bool> {
        let catalog_id = canonical_catalog_id(catalog_id)?;
        validate_session(&session, &catalog_id)?;
        let mut writers = self.writers.lock();
        let Some(writer) = writers.get_mut(&catalog_id) else {
            return Ok(false);
        };
        if writer.token != writer_token || revision == 0 || revision <= writer.revision {
            return Ok(false);
        }
        // Record the attempt before I/O so an older request cannot win after a failure.
        writer.revision = revision;
        let primary = self.directory.join(format!("{catalog_id}.json"));
        let previous = self.directory.join(format!("{catalog_id}.previous.json"));
        let current = match read_snapshot(&primary, &catalog_id) {
            Ok(current) => current,
            Err(AppError::Io(error)) => return Err(error.into()),
            // A corrupt primary must never replace the last valid backup.
            Err(_) => None,
        };
        if current.as_ref() == Some(&session) {
            return Ok(true);
        }
        let bytes = encode_snapshot(session)?;
        if bytes.len() as u64 > MAX_SESSION_BYTES {
            return Err(AppError::InvalidArgument(
                "session exceeds size limit".into(),
            ));
        }
        fs::create_dir_all(&self.directory)?;
        if let Some(current) = current {
            atomic_write(&previous, &encode_snapshot(current)?)?;
        }
        atomic_write(&primary, &bytes)?;
        Ok(true)
    }
}

fn canonical_catalog_id(id: &str) -> AppResult<String> {
    let uuid = Uuid::parse_str(id)
        .map_err(|_| AppError::InvalidArgument("invalid catalog identity".into()))?;
    Ok(uuid.to_string())
}

fn validate_session(session: &Value, catalog_id: &str) -> AppResult<()> {
    let valid_root = match session["root"]["kind"].as_str() {
        Some("all" | "favorites") => true,
        Some("source") => session["root"]["identityKey"]
            .as_str()
            .is_some_and(|key| !key.trim().is_empty()),
        Some("collection") => session["root"]["collectionId"]
            .as_u64()
            .is_some_and(|id| id > 0),
        _ => false,
    };
    let valid_ids = session["selectedAssetIds"]
        .as_array()
        .is_some_and(|ids| ids.iter().all(|id| id.as_u64().is_some_and(|id| id > 0)));
    if session["version"].as_u64() != Some(1)
        || session["catalogId"].as_str() != Some(catalog_id)
        || !valid_root
        || !valid_ids
        || !session["query"]["filter"].is_object()
        || !matches!(session["viewMode"].as_str(), Some("grid" | "single"))
        || !session["gridScrollTop"]
            .as_f64()
            .is_some_and(|value| value >= 0.0)
        || !(session["activeAssetId"].is_null()
            || session["activeAssetId"].as_u64().is_some_and(|id| id > 0))
    {
        return Err(AppError::InvalidArgument("invalid photo session".into()));
    }
    Ok(())
}

fn encode_snapshot(session: Value) -> AppResult<Vec<u8>> {
    let checksum = blake3::hash(&serde_json::to_vec(&session)?)
        .to_hex()
        .to_string();
    Ok(serde_json::to_vec(&SessionEnvelope {
        format: 1,
        checksum,
        session,
    })?)
}

fn read_snapshot(path: &Path, catalog_id: &str) -> AppResult<Option<Value>> {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if !metadata.is_file() || metadata.len() > MAX_SESSION_BYTES {
        return Err(AppError::InvalidArgument(
            "invalid session file size".into(),
        ));
    }
    let envelope: SessionEnvelope = serde_json::from_slice(&fs::read(path)?)?;
    if envelope.format != 1
        || blake3::hash(&serde_json::to_vec(&envelope.session)?)
            .to_hex()
            .as_str()
            != envelope.checksum
    {
        return Err(AppError::InvalidArgument("invalid session checksum".into()));
    }
    validate_session(&envelope.session, catalog_id)?;
    Ok(Some(envelope.session))
}

fn atomic_write(destination: &Path, bytes: &[u8]) -> AppResult<()> {
    let parent = destination
        .parent()
        .ok_or_else(|| AppError::InvalidArgument("session path has no parent".into()))?;
    let temporary = parent.join(format!(".session-{}.tmp", Uuid::new_v4()));
    let result = (|| -> AppResult<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, destination)?;
        #[cfg(unix)]
        fs::File::open(parent)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}
