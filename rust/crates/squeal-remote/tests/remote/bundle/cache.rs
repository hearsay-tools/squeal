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

const CLEAN_PNPM: &str = "8993832f1c3d7404bf009e79e80055175363c2d66544a4778029282a0561d270";

fn pnpm(root: &Path) {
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
}

#[test]
fn installed_probes_match_node_26_and_22_and_recheck_graph_and_patches() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut c = InstalledFingerprintCache::new(root);
    let mut fp = || c.fingerprint_at(4e12).unwrap();
    assert_eq!(fp(), "none");
    pnpm(root);
    let clean = fp();
    assert_eq!(clean, CLEAN_PNPM);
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

#[test]
fn hard_install_errors_survive_pnpm_fallbacks() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    pnpm(root);
    put(
        root,
        "node_modules/.pnpm/lock.yaml",
        "lockfileVersion: '9.0'\nimporters:\n  .: {}\n  pkg: {}\nsnapshots:\n",
    );
    let mut cache = InstalledFingerprintCache::new(root);
    let clean = cache.fingerprint_at(4e12).unwrap();
    // pnpm treats a failed importer listing as empty and unreadable layout as absent.
    put(root, "pkg/node_modules", "not a directory");
    assert_eq!(cache.fingerprint_at(4e12).unwrap(), clean);
    for path in ["pkg/node_modules", "node_modules/.modules.yaml"] {
        let file = root.join(path);
        fs::remove_file(&file).unwrap();
        symlink(file.file_name().unwrap(), &file).unwrap();
        for result in [installed_fingerprint(root), cache.fingerprint_at(4e12)] {
            let error = result.unwrap_err();
            assert!(error.to_string().contains(path), "{error}");
        }
        fs::remove_file(file).unwrap();
    }
    pnpm(root);
    assert_eq!(cache.fingerprint_at(4e12).unwrap(), CLEAN_PNPM);
}

#[cfg(target_os = "linux")]
mod raw {
    use super::super::script;
    use super::*;
    use squeal_remote::{
        package_manager::{ManagerPlace, host_tools},
        tree_install::{InstallPlace, install_tree},
        tree_wire::InstallAnswer,
    };
    use squeal_worktree::WorktreeEnv;
    use std::ffi::OsStr;

    fn install(root: &Path, lock: &str) -> InstallAnswer {
        let env = WorktreeEnv::new(
            root.into(),
            root.into(),
            root.into(),
            root.join("git"),
            None,
            [("PATH".into(), ".:/bin".into())].into(),
        )
        .unwrap();
        install_tree(InstallPlace {
            manager: ManagerPlace {
                env: &env,
                tools: &host_tools(Path::new("/bin/node")),
                managers: &root.join("pm"),
                output: &mut |_| {},
                cancelled: None,
            },
            record: &root.join("installed.json"),
            locks: &[(lock, "id")].into_iter().collect(),
            keep_modules: false,
            on_path: &mut |_| {},
        })
        .unwrap()
    }

    fn check(root: &Path, warm: &mut InstalledFingerprintCache, expected: &str) {
        let mut cold = InstalledFingerprintCache::new(root);
        assert_eq!(cold.fingerprint_at(4e12).unwrap(), expected);
        assert_eq!(warm.fingerprint_at(4e12).unwrap(), expected);
        assert_eq!(warm.fingerprint_at(4e12).unwrap(), expected);
        assert_eq!(installed_fingerprint(root).unwrap(), expected);
    }

    #[test]
    fn pnpm_raw_dotfile_does_not_hide_an_unlisted_package_from_repair() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        pnpm(root);
        put(root, "pnpm-lock.yaml", "lock");
        script(root, "pnpm", ":");
        let run = || install(root, "pnpm-lock.yaml");
        let mut cache = InstalledFingerprintCache::new(root);
        check(root, &mut cache, CLEAN_PNPM);
        assert!(run().ran);
        fs::write(root.join(OsStr::from_bytes(b"node_modules/.junk\xff")), "x").unwrap();
        assert!(!run().ran);
        put(
            root,
            "node_modules/a/package.json",
            r#"{"name":"a","version":"1"}"#,
        );
        check(
            root,
            &mut cache,
            "044926a5eb748c9f7b6f6d0d93eed07d0ccf51992cb349a292390df123559dfc",
        );
        let repair = run();
        assert!(repair.ran && repair.again);
        assert!(!root.join("node_modules/a").exists());
        assert!(!run().ran);
    }

    #[test]
    fn bun_raw_patch_never_aliases_a_real_replacement_character() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        put(root, "bun.lock", "a");
        script(root, "bun", ":");
        let run = || install(root, "bun.lock");
        let mut cache = InstalledFingerprintCache::new(root);
        let clean = "572a2df0983268f83e19001d66b41a8ed564a443929c1ec72da2a35f47bfb072";
        check(root, &mut cache, clean);
        assert!(run().ran);
        fs::create_dir(root.join("patches")).unwrap();
        fs::write(root.join(OsStr::from_bytes(b"patches/k\xff")), "x").unwrap();
        check(root, &mut cache, clean);
        assert!(!run().ran);
        put(root, "patches/k\u{fffd}", "y");
        // Exactly one patch header and payload, for the representable name only.
        check(
            root,
            &mut cache,
            "4cf287416c75e0e2943e784d807fea8d916f24dbf705be08c70595778c1edce3",
        );
        let repair = run();
        assert!(repair.ran && repair.again);
        assert!(!run().ran);
    }
}
