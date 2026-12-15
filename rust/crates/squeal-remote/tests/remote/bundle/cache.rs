use squeal_remote::{blob_cache::*, tree_wire::tree_blob};
#[cfg(target_os = "linux")]
use std::os::unix::ffi::OsStrExt;
use std::{
    fs,
    os::unix::fs::symlink,
    path::Path,
    time::{Duration, SystemTime},
};

fn put(root: &Path, name: &str, bytes: &str) {
    let p = root.join(name);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, bytes).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn blob_cache_distinguishes_raw_names_from_replacement_characters() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let raw = b"a\xff";
    fs::write(root.join(std::ffi::OsStr::from_bytes(raw)), "one").unwrap();
    put(root, "a\u{fffd}", "two");
    let mut cache = BlobCache::new(root);
    assert_eq!(cache.blob_at(raw, 4e12), Some(tree_blob(b"one")));
    assert_eq!(
        cache.blob_at("a\u{fffd}".as_bytes(), 4e12),
        Some(tree_blob(b"two"))
    );
}

#[test]
fn racy_edits_retarget_and_evict() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let raw = b"a";
    let file = root.join("a");
    fs::write(&file, "one").unwrap();
    let same_time = SystemTime::now();
    fs::File::open(&file)
        .unwrap()
        .set_modified(same_time)
        .unwrap();
    let t = same_time
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_millis() as f64;
    let mut c = BlobCache::new(root);
    assert_eq!(c.blob_at(raw, t), Some(tree_blob(b"one")));
    fs::write(&file, "two").unwrap();
    fs::File::open(&file)
        .unwrap()
        .set_modified(same_time)
        .unwrap();
    assert_eq!(c.blob_at(raw, t + 100.), Some(tree_blob(b"two")));
    assert_eq!(c.blob_at(raw, t + 3000.), Some(tree_blob(b"two")));
    for link in ["x", "y"] {
        symlink(link, root.join("link")).unwrap();
        let answer = c.blobs(&["link", "missing", "../escape", ".git/config", "link"]);
        assert_eq!(answer.len(), 4);
        assert_eq!(answer[b"link".as_slice()], Some(tree_blob(link.as_bytes())));
        assert_eq!(answer.values().flatten().count(), 1);
        fs::remove_file(root.join("link")).unwrap();
    }
    c.evict(&[raw]);
    fs::remove_file(file).unwrap();
    assert_eq!(c.blob_at(raw, t + 4000.), None);
    c.clear();
}

#[test]
fn installed_probes_match_node_26_and_22_and_recheck_graph_and_patches() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut c = InstalledFingerprintCache::new(root);
    let mut fp = || c.fingerprint_at(4e12).unwrap();
    assert_eq!(fp(), "none");
    put(
        root,
        "node_modules/.modules.yaml",
        r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}"#,
    );
    put(
        root,
        "node_modules/.pnpm/lock.yaml",
        "lockfileVersion: '9.0'\nimporters:\n  .: {}\nsnapshots:\n",
    );
    let clean = fp();
    assert_eq!(
        clean,
        "8993832f1c3d7404bf009e79e80055175363c2d66544a4778029282a0561d270"
    );
    assert_eq!(clean, fp());
    put(
        root,
        "node_modules/extra/package.json",
        r#"{"name":"extra","version":"1"}"#,
    );
    assert_eq!(
        fp(),
        "1e8f056a970c04f65500ee2ef7831f090ea4aa678845a60508219d5e166343c1"
    );
    put(root, "node_modules/.modules.yaml", "{}");
    assert_eq!(clean, fp());
    put(root, ".pnp.cjs", "pnp");
    put(root, ".yarn/patches/a.patch", "abc");
    let old = fp();
    assert_eq!(
        old,
        "54c80d5d469def6282961efd19d53625f3b3a0989ecb765c2699625b852163c0"
    );
    put(root, ".yarn/patches/a.patch", "changed");
    assert_ne!(old, fp());
    put(root, "target", "x");
    symlink("../../target", root.join(".yarn/patches/link")).unwrap();
    let before = fp();
    put(root, "target", "y");
    assert_ne!(before, fp());
    c.on_invalidate(&[".yarn/patches/a.patch"]);
    assert_eq!(
        c.fingerprint().unwrap(),
        installed_fingerprint(root).unwrap()
    );
}

#[test]
fn npm_nested_scope_changes_without_lockfile_edits() {
    let tmp = tempfile::tempdir().unwrap();
    let r = tmp.path();
    put(
        r,
        "node_modules/@scope/a/package.json",
        r#"{"name":"@scope/a","version":"1"}"#,
    );
    put(
        r,
        "node_modules/.package-lock.json",
        r#"{"lockfileVersion":3,"packages":{"node_modules/@scope/a":{"version":"1"}}}"#,
    );
    fs::File::open(r.join("node_modules/@scope/a"))
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(60))
        .unwrap();
    let mut c = InstalledFingerprintCache::new(r);
    let clean = c.fingerprint_at(4e12).unwrap();
    assert_ne!(clean, "none");
    fs::remove_dir_all(r.join("node_modules/@scope/a")).unwrap();
    assert_ne!(clean, c.fingerprint_at(4e12).unwrap());
    for path in [
        "app/pnpm-lock.yaml",
        "nested/.pnp.cjs",
        ".rush/temp/x",
        "node_modules",
        "patches/a",
        ".yarn/patches/a",
    ] {
        assert!(touches_installed(path), "{path}");
    }
    assert!(!touches_installed("src/index.ts"));
}
