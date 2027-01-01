//! 032-1256: who may read or write the rows that `squeal_store::withdrawn` hides,
//! and who opens a store without hiding them.
use std::{collections::BTreeMap, fs, path::Path};

/// Reads of rows as they are. Each is safe for one of these reasons:
/// - a list of inputs belongs to its producer's key, and the row of the reader is
///   asked by the bare name beside it (`list`);
/// - it only keeps an import from moving a key (`kept`);
/// - it reads an outcome only, or keeps more than it has to (`index`): a key or a
///   named index is not searched through a view;
/// - it copies what an older version saved, at its key (`copy`).
const READS: &[(&str, usize, &str)] = &[
    ("squeal-ci/src/transfer/lists.rs", 3, "kept"),
    ("squeal-cli/src/status_at/inputs.rs", 1, "list"),
    ("squeal-cli/src/status_wait/one_run.rs", 1, "index"),
    ("squeal-cli/src/status_wait/walks.rs", 1, "list"),
    ("squeal-cli/src/why/extras.rs", 1, "list"),
    ("squeal-daemon/src/context/confirmation.rs", 1, "list"),
    ("squeal-daemon/src/context/paths.rs", 1, "list"),
    ("squeal-daemon/src/context/quiet.rs", 1, "list"),
    ("squeal-daemon/src/hook_read/own_proof.rs", 1, "list"),
    ("squeal-daemon/src/hook_read/owner/durable.rs", 2, "list"),
    ("squeal-daemon/src/hook_read/owner/lists.rs", 1, "list"),
    ("squeal-daemon/src/inventory/handover.rs", 2, "list"),
    ("squeal-daemon/src/inventory/lists.rs", 4, "list"),
    ("squeal-daemon/src/inventory/sweep.rs", 2, "index"),
    ("squeal-daemon/src/registration/drive/claims.rs", 1, "index"),
    ("squeal-daemon/src/results/legacy.rs", 3, "copy"),
    ("squeal-daemon/src/results/write/setup.rs", 1, "index"),
    (
        "squeal-daemon/src/service/cleaner/aging/rules.rs",
        1,
        "index",
    ),
    ("squeal-daemon/src/test_news/attribution.rs", 1, "list"),
    ("squeal-daemon/src/test_news/cache.rs", 1, "index"),
    ("squeal-daemon/src/test_news/concerned.rs", 4, "index"),
    ("squeal-states/src/claims.rs", 1, "index"),
];

/// Who opens a database by itself. A store with the two tables needs
/// `withdrawn::hide` before the first read of them.
const OPENS: &[(&str, bool)] = &[
    ("squeal-ci/src/transfer/repository.rs", true),
    ("squeal-cli/src/hold/permit/mod.rs", false),
    ("squeal-cli/src/hold/store.rs", false),
    ("squeal-cli/src/init/codex/store.rs", false),
    ("squeal-cli/src/init/codex/update.rs", false),
    ("squeal-cli/src/lifecycle/store.rs", false),
    ("squeal-cli/src/retry/mod.rs", true),
    ("squeal-cli/src/run/lint.rs", false),
    ("squeal-cli/src/run/live/paced.rs", false),
    ("squeal-cli/src/run/narrow.rs", false),
    ("squeal-cli/src/status_wait/one_run.rs", true),
    ("squeal-cli/src/update/active/recorded.rs", false),
    ("squeal-cli/src/update/stop.rs", false),
    ("squeal-code-pass/src/store/mod.rs", false),
    ("squeal-daemon/src/registration/drive/kept/narrow.rs", false),
    ("squeal-daemon/src/registration/root_lock.rs", false),
    ("squeal-daemon/src/registration/shared/take.rs", false),
    ("squeal-daemon/src/service/cleaner/daily.rs", false),
    ("squeal-daemon/src/writer/database.rs", true),
    ("squeal-daemon/src/writer/reader.rs", false),
    ("squeal-daemon/src/writer/recovery.rs", false),
    ("squeal-daemon/src/writer/recovery/rotate.rs", false),
    ("squeal-lint/src/store/mod.rs", false),
    ("squeal-presence/src/host/permits.rs", false),
    ("squeal-presence/src/host/pool/permit.rs", false),
    ("squeal-presence/src/probes.rs", false),
    (
        "squeal-remote/src/providers/bootstrap/bundle_cache.rs",
        false,
    ),
    ("squeal-states/src/queue.rs", false),
    ("squeal-status/src/notice/wal.rs", false),
    ("squeal-status/src/snapshot/queries.rs", false),
    ("squeal-store/src/read.rs", true),
    ("squeal-store/src/read_only.rs", true),
];

/// The product's sources by their path below `rust/crates`.
fn sources() -> BTreeMap<String, String> {
    fn walk(crates: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            if path.is_dir() {
                if !matches!(name, "tests" | "parity") {
                    walk(crates, &path, out);
                }
            } else if name.ends_with(".rs") && !name.ends_with("tests.rs") && name != "parity.rs" {
                let short = path.strip_prefix(crates).unwrap().to_str().unwrap();
                out.insert(short.into(), fs::read_to_string(&path).unwrap());
            }
        }
    }
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(crates).unwrap() {
        let src = entry.unwrap().path().join("src");
        if src.is_dir() {
            walk(crates, &src, &mut out);
        }
    }
    assert!(out.len() > 500);
    out
}

/// How often `text` names a table of `main.` behind one of these words.
fn named(text: &str, reads: bool) -> usize {
    ["main.known_states", "main.test_file_keys"]
        .iter()
        .flat_map(|table| text.match_indices(table))
        .filter(|(at, _)| {
            let before = text[..*at].trim_end();
            let read = before.ends_with("JOIN")
                || before.ends_with("FROM") && !before.ends_with("DELETE FROM");
            read == reads
        })
        .count()
}

#[test]
fn only_these_read_the_rows_as_they_are() {
    let files = sources();
    let found: Vec<_> = (files.iter())
        .map(|(file, text)| (file.as_str(), named(text, true)))
        .filter(|(_, n)| *n > 0)
        .collect();
    let mut allowed: Vec<_> = READS.iter().map(|(file, n, _)| (*file, *n)).collect();
    allowed.sort_unstable();
    assert_eq!(
        found, allowed,
        "read the bare name, which hides what a new file made unproven; or say in READS why the \
         rows as they are cannot tell an old pass"
    );
    // Elsewhere a table can only be named to write it.
    let elsewhere = files.keys().filter(|f| !f.starts_with("squeal-daemon/"));
    // The view itself, and a module that is only compiled for tests.
    let not = [
        "squeal-store/src/withdrawn.rs",
        "squeal-status/src/snapshot/queries.rs",
    ];
    for file in elsewhere.filter(|f| !not.contains(&f.as_str())) {
        assert_eq!(named(&files[file], false), 0, "{file}");
    }
}

#[test]
fn whoever_opens_a_store_hides_them() {
    let files = sources();
    let opens = ["Connection::open(", "Connection::open_with_flags("];
    let found: Vec<_> = (files.iter())
        .filter(|(_, text)| opens.iter().any(|o| text.contains(o)))
        .map(|(file, text)| (file.as_str(), text.contains("withdrawn::hide")))
        .collect();
    let mut allowed = OPENS.to_vec();
    allowed.sort_unstable();
    assert_eq!(
        found, allowed,
        "a connection that reads known_states or test_file_keys needs squeal_store::withdrawn::hide"
    );
    for (file, _) in OPENS.iter().filter(|(_, hides)| !hides) {
        let reads = [
            "FROM known_states",
            "FROM test_file_keys",
            "JOIN known_states",
        ];
        let shown = *file == "squeal-status/src/snapshot/queries.rs";
        assert!(
            shown || !reads.iter().any(|r| files[*file].contains(r)),
            "{file}"
        );
    }
}
