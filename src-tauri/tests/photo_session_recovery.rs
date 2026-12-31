use std::fs;
use std::path::PathBuf;

use photo_organizer_lib::photo_session::PhotoSessionStore;
use serde_json::{Value, json};

const CATALOG: &str = "8bd4475e-e920-46eb-bf4e-219a7fe67d62";
const OTHER_CATALOG: &str = "bf0ec778-383f-45d6-8959-cbe1f375103a";

fn test_directory() -> tempfile::TempDir {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../test-data/.tmp");
    fs::create_dir_all(&root).expect("create test-owned directory");
    tempfile::Builder::new()
        .prefix("会话 recovery Ж ")
        .tempdir_in(root)
        .expect("create test-owned session directory")
}

fn snapshot(catalog_id: &str, marker: &str, count: usize) -> Value {
    json!({
        "version": 1,
        "catalogId": catalog_id,
        "root": { "kind": "all" },
        "query": { "filter": {} },
        "viewMode": "grid",
        "activeAssetId": 42,
        "selectedAssetIds": (1..=count).collect::<Vec<_>>(),
        "gridScrollTop": 1200,
        "marker": marker
    })
}

#[test]
fn interrupted_write_keeps_last_committed_session_and_ignores_partial_file() {
    let directory = test_directory();
    let store = PhotoSessionStore::new(directory.path().to_path_buf());
    let opened = store.open(CATALOG).expect("open empty session");
    assert!(opened.session.is_none());
    let saved = snapshot(CATALOG, "committed", 30_000);
    assert!(
        store
            .save(CATALOG, &opened.writer_token, 1, saved.clone())
            .expect("save")
    );

    // A process may stop after writing a temporary file and before renaming it.
    let partial = directory
        .path()
        .join("sessions")
        .join(".session-interrupted.tmp");
    fs::write(&partial, b"{incomplete").expect("write interrupted test artifact");
    let reopened = store.open(CATALOG).expect("reopen after interruption");
    assert_eq!(reopened.session.as_ref(), Some(&saved));
    assert!(partial.exists());
}

#[test]
fn corrupt_current_falls_back_without_destroying_evidence() {
    let directory = test_directory();
    let store = PhotoSessionStore::new(directory.path().to_path_buf());
    let opened = store.open(CATALOG).expect("open");
    let previous = snapshot(CATALOG, "previous", 2);
    assert!(
        store
            .save(CATALOG, &opened.writer_token, 1, previous.clone())
            .expect("save previous")
    );
    let current = snapshot(CATALOG, "current", 3);
    assert!(
        store
            .save(CATALOG, &opened.writer_token, 2, current.clone())
            .expect("save current")
    );
    let session_dir = directory.path().join("sessions");
    let current_path = session_dir.join(format!("{CATALOG}.json"));
    let previous_path = session_dir.join(format!("{CATALOG}.previous.json"));
    let previous_bytes = fs::read(&previous_path).expect("read previous session");
    assert!(
        store
            .save(CATALOG, &opened.writer_token, 3, current)
            .expect("save identical session")
    );
    assert_eq!(
        fs::read(&previous_path).expect("read preserved previous"),
        previous_bytes
    );
    fs::write(&current_path, b"{corrupt current").expect("damage test-owned current session");
    let reopened = store.open(CATALOG).expect("recover previous");
    assert!(reopened.recovered);
    assert_eq!(reopened.session.as_ref(), Some(&previous));
    assert_eq!(
        fs::read(&current_path).expect("read damaged current"),
        b"{corrupt current"
    );

    fs::write(&previous_path, b"{corrupt previous").expect("damage test-owned backup");
    let failed = store.open(CATALOG).expect("safe fallback");
    assert!(failed.session.is_none());
    assert!(failed.warning.is_some());
    assert_eq!(
        fs::read(&previous_path).expect("read damaged previous"),
        b"{corrupt previous"
    );
}

#[test]
fn stale_writers_and_out_of_order_revisions_cannot_replace_newer_state() {
    let directory = test_directory();
    let store = PhotoSessionStore::new(directory.path().to_path_buf());
    let first = store.open(CATALOG).expect("first writer");
    let newest = snapshot(CATALOG, "revision 3", 3);
    assert!(
        store
            .save(CATALOG, &first.writer_token, 3, newest.clone())
            .expect("save newest")
    );
    assert!(
        !store
            .save(
                CATALOG,
                &first.writer_token,
                2,
                snapshot(CATALOG, "revision 2", 2)
            )
            .expect("reject old revision")
    );
    let second = store.open(CATALOG).expect("new writer");
    assert_eq!(second.session.as_ref(), Some(&newest));
    assert!(
        !store
            .save(
                CATALOG,
                &first.writer_token,
                4,
                snapshot(CATALOG, "stale writer", 4)
            )
            .expect("reject stale writer")
    );
    assert!(
        store
            .save(
                CATALOG,
                &second.writer_token,
                1,
                snapshot(CATALOG, "new writer", 1)
            )
            .expect("save new writer")
    );
    let other = store.open(OTHER_CATALOG).expect("open another catalog");
    assert!(other.session.is_none());
}
