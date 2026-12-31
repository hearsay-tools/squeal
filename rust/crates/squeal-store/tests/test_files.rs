//! `testFileKeys.list` reads the frozen schema, including the nullable key and pending phase.

mod common;

use squeal_store::repos::{PendingPhase, test_file_keys};
use squeal_store::{StoreError, StoreKind, read};

#[test]
fn bad_pending_is_a_codec_error_only_for_the_selected_worktree() {
    let dir = common::TempDir::new("bad-pending");
    let path = dir.path().join("store.sqlite");
    let db = common::load_section(&common::section(StoreKind::Main), "", &path);
    db.execute_batch("INSERT INTO main.test_file_keys VALUES ('peer', '', 'a', 'key', 1, 'stuck')")
        .unwrap();
    let error = read(&path, StoreKind::Main, |s| {
        assert!(test_file_keys(s, "own")?.is_empty());
        test_file_keys(s, "peer")
    })
    .unwrap_err();
    assert!(matches!(error, StoreError::Decode { column, reason, .. }
        if column == "pending" && reason == "has unexpected value stuck"));
}

#[test]
fn list_keeps_sqlite_order_identity_and_independent_nulls() {
    let dir = common::TempDir::new("keys");
    let path = dir.path().join("store.sqlite");
    let db = common::load_section(&common::section(StoreKind::Main), "", &path);
    // SQLite puts the private-use character before the astral one, unlike a JS string sort.
    db.execute_batch(
        "INSERT INTO main.test_file_keys VALUES
         ('w', 'b', 'a', NULL, 4, NULL),
         ('w', 'a', '😀', 'k', 3, 'running'),
         ('w', 'a', '\u{e000}', NULL, 2, 'queued'),
         ('w', 'a', 'a', '', 1, NULL)",
    )
    .unwrap();
    let keys = read(&path, StoreKind::Main, |s| test_file_keys(s, "w")).unwrap();
    let rows: Vec<_> = keys
        .iter()
        .map(|k| (k.id(), k.key.as_deref(), k.revision, k.pending))
        .collect();
    assert_eq!(
        rows,
        [
            ("a\0a".into(), Some(""), 1, None),
            ("a\0\u{e000}".into(), None, 2, Some(PendingPhase::Queued)),
            ("a\0😀".into(), Some("k"), 3, Some(PendingPhase::Running)),
            ("b\0a".into(), None, 4, None),
        ]
    );
}

/// Row 032-1233: a whole listing leaves the rows that it does not change, and
/// says once which revision it listed.
#[test]
fn a_row_that_the_last_whole_listing_left_has_its_revision() {
    let dir = common::TempDir::new("listed");
    let path = dir.path().join("store.sqlite");
    let db = common::load_section(&common::section(StoreKind::Main), "", &path);
    db.execute_batch(
        "INSERT INTO main.test_file_keys VALUES
         ('w', 'a', 'left', 'k', 2, NULL), ('w', 'a', 'moved', 'k', 7, NULL),
         ('w', 'a', 'withdrawn', NULL, 3, 'queued'), ('peer', 'a', 'left', 'k', 2, NULL);
         INSERT INTO revisions VALUES ('w', 6, 1, NULL, 0, 'watch', '[]'),
         ('w', 7, 1, NULL, 0, 'watch', '[]'), ('peer', 9, 1, NULL, 0, 'watch', '[]');",
    )
    .unwrap();
    let seen = |wt: &str| {
        let keys = read(&path, StoreKind::Main, |s| test_file_keys(s, wt)).unwrap();
        keys.iter().map(|k| k.revision).collect::<Vec<_>>()
    };
    // As stable and each beta before this one leave a store.
    assert_eq!(seen("w"), [2, 7, 3]);
    let listed = |revision: &str| {
        let sql = "INSERT OR REPLACE INTO meta VALUES ('dev.ledger.w.listed', ?)";
        db.execute(sql, [revision]).unwrap();
    };
    listed("6");
    assert_eq!(seen("w"), [6, 7, 6]);
    assert_eq!(seen("peer"), [2]);
    listed("7");
    assert_eq!(seen("w"), [7, 7, 7]);
    // Left by a worktree of this name that another version ended, or damaged.
    for stale in ["8", "500", "x", "", "-1"] {
        listed(stale);
        assert_eq!(seen("w"), [2, 7, 3], "{stale}");
    }
}
