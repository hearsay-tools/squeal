//! 032-1151: count what the edit withdraws before the next listing can
//! restore any key. The marker is present even with no package to resolve.
use super::fixture::*;
use squeal_daemon::journal::{self, Journal};
use std::{collections::BTreeMap, fs, os::unix::fs::symlink};

const N: u32 = 24;

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn one_edit_beside_module_is_one_withdrawal() {
    one_edit(false);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn unrelated_save_after_confirmation_does_not_veto_the_subset() {
    one_edit(true);
}

fn one_edit(save: bool) {
    let repo = Repo::live(PASS, true);
    for i in 1..N {
        let name = repo.root.join(format!("{i}.test.mjs"));
        fs::write(name, format!("import 'node:module'; {PASS}")).unwrap();
    }
    let mut j = repo.start("owner");
    drive(&mut j, |j| {
        j.engine().control().ready && j.engine().status().files.iter().all(|f| f.current)
    });
    let count = || -> (u32, u32) {
        repo.read(|tx| {
            tx.query_row(
                "SELECT count(key), (SELECT count(*) FROM known_states s JOIN checks c
             ON c.id=s.check_id WHERE validity='current' AND c.kind='file') FROM test_file_keys",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
    };
    assert_eq!(count(), (N, N));
    fs::write(repo.root.join("x.test.mjs"), format!("{PASS}// edit")).unwrap();
    assert!(!j.engine_mut().confirm_inputs(1000).unwrap());
    if save {
        fs::write(repo.root.join("peer.mjs"), "export default 2;").unwrap();
    }
    let before = repo.writer.stats().committed_changes;
    commit(&mut j);
    let changed = repo.writer.stats().committed_changes - before;
    assert_eq!(count(), (N - 1, N - 1), "{changed} rows written");
    assert!(changed < u64::from(N), "{changed} rows written");
    ready(&mut j);
    assert_eq!(count(), (N, N - 1));
    let warm = keys(&j);
    j.retire().unwrap();
    let mut cold = repo.start("cold");
    ready(&mut cold);
    assert_eq!(warm, keys(&cold));
    cold.retire().unwrap();
}

fn keys(j: &Journal) -> BTreeMap<String, String> {
    j.engine()
        .status()
        .files
        .into_iter()
        .map(|f| (f.file.path, f.key))
        .collect()
}

#[derive(Clone, Copy, Debug)]
enum Change {
    Bytes,
    Lock,
    Nearer,
    Link,
}

#[derive(Clone, Copy)]
enum Stop {
    Never,
    BeforeCommit,
    AfterCommit,
}

fn drift(change: Change, stop: Stop) {
    let repo = Repo::live(PASS, true);
    let root = &repo.root;
    let modules = root.join("node_modules");
    let lock = modules.join(".package-lock.json");
    let write = |path: &std::path::Path, value: &str| fs::write(path, value).unwrap();
    let package = |p: &std::path::Path| {
        fs::create_dir_all(p).unwrap();
        write(
            &p.join("package.json"),
            r#"{"name":"p","version":"1.0.0","main":"index.js"}"#,
        );
        write(&p.join("index.js"), "module.exports = 1;");
    };
    if matches!(change, Change::Link) {
        for name in [".real", ".other"] {
            package(&modules.join(name));
        }
        symlink(".real", modules.join("p")).unwrap();
    } else {
        package(&modules.join("p"));
    }
    let first = r#"{"lockfileVersion":3,"packages":{"node_modules/p":{"version":"1.0.0"}}}"#;
    write(&lock, first);
    fs::create_dir(root.join("sub")).unwrap();
    for i in 1..8 {
        let prefix = if i == 1 { "import 'node:module';" } else { "" };
        write(
            &root.join(format!("sub/{i}.test.mjs")),
            &format!("{prefix}import 'p';{PASS}"),
        );
    }
    let mut j = repo.start("owner");
    drive(&mut j, |j| {
        j.engine().control().ready && j.engine().status().files.iter().all(|f| f.current)
    });
    let id = j.engine().worktree().to_owned();
    let before = keys(&j);
    assert_eq!(before.len(), 8);
    write(&root.join("x.test.mjs"), "throw Error('edited');");
    assert!(!j.engine_mut().confirm_inputs(1000).unwrap());
    assert_eq!(
        j.engine().pending_withdrawal().unwrap().len(),
        1,
        "{change:?}"
    );
    match change {
        Change::Bytes => write(
            &modules.join("p/index.js"),
            "require('node:child_process'); module.exports = 2;",
        ),
        Change::Lock => write(&lock, &first.replace("1.0.0", "2.0.0")),
        Change::Nearer => package(&root.join("sub/node_modules/p")),
        Change::Link => {
            // Even the same lock bytes and a shadowed package name are not a proof.
            fs::remove_file(modules.join("p")).unwrap();
            symlink(".other", modules.join("p")).unwrap();
        }
    }
    assert!(j.engine().pending_withdrawal().is_none(), "{change:?}");
    if !matches!(stop, Stop::BeforeCommit) {
        commit(&mut j);
        let count: i64 =
            repo.read(|tx| tx.query_row("SELECT count(key) FROM test_file_keys", [], |r| r.get(0)));
        assert_eq!(count, 0, "{change:?}");
    }
    if !matches!(stop, Stop::Never) {
        // A killed owner cannot hand the next one its in-memory proof.
        drop(j);
        journal::fence(&repo.writer, &id).unwrap();
        j = repo.start("again");
    }
    ready(&mut j);
    let after = keys(&j);
    assert_ne!(before["x.test.mjs"], after["x.test.mjs"]);
    if matches!(change, Change::Bytes | Change::Lock) {
        assert_ne!(
            before["sub/2.test.mjs"], after["sub/2.test.mjs"],
            "{change:?}"
        );
    }
    for f in j.engine().status().files {
        assert!(!f.current || f.key == before[&f.file.path], "{change:?}");
    }
    j.retire().unwrap();
    let mut cold = repo.start("cold");
    ready(&mut cold);
    assert_eq!(after, keys(&cold), "{change:?}");
    cold.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn changed_install_with_a_module_marker_withdraws_before_discovery() {
    for change in [Change::Bytes, Change::Lock, Change::Nearer, Change::Link] {
        drift(change, Stop::Never);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn restart_on_either_side_of_the_revision_cannot_reuse_marker_proof() {
    for change in [Change::Bytes, Change::Lock, Change::Nearer, Change::Link] {
        for stop in [Stop::BeforeCommit, Stop::AfterCommit] {
            drift(change, stop);
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Late {
    Imports,
    Exports,
    Lock,
    PnpmLayout,
    Tsconfig,
    Head,
    NearerManifest,
    NearerTsconfig,
    NearerLock,
    Index,
}

fn late(change: Late) {
    let repo = Repo::live(PASS, true);
    let root = &repo.root;
    let write = |path: &str, value: &str| fs::write(root.join(path), value).unwrap();
    let manifest =
        r##"{"name":"self","imports":{"#v":"./good.cjs"},"exports":{"./v":"./good.cjs"}}"##;
    if matches!(change, Late::PnpmLayout) {
        fs::create_dir(root.join("node_modules/.pnpm")).unwrap();
        write(
            "node_modules/.pnpm/lock.yaml",
            "lockfileVersion: '9.0'\nimporters:\n  .: {}\n",
        );
        write(
            "node_modules/.modules.yaml",
            r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}"#,
        );
    }
    write("package.json", manifest);
    write("package-lock.json", r#"{"lockfileVersion":3}"#);
    write("tsconfig.json", "{}");
    write("good.cjs", "module.exports = 1;");
    write("bad.cjs", "throw Error('wrong package');");
    fs::create_dir(root.join("sub")).unwrap();
    let specifier = if matches!(change, Late::Exports) {
        "self/v"
    } else {
        "#v"
    };
    for i in 1..8 {
        write(
            &format!("sub/{i}.test.mjs"),
            &format!("import 'node:module'; import '{specifier}'; {PASS}"),
        );
    }
    let mut j = repo.start("owner");
    drive(&mut j, |j| {
        j.engine().control().ready && j.engine().status().files.iter().all(|f| f.current)
    });
    let before = keys(&j);
    assert_eq!(before.len(), 8);
    write("x.test.mjs", &format!("{PASS}// edit"));
    assert!(!j.engine_mut().confirm_inputs(1000).unwrap());
    assert_eq!(j.engine().pending_withdrawal().unwrap().len(), 1);
    match change {
        Late::Imports => write("package.json", &manifest.replacen("good", "bad", 1)),
        Late::Exports => write(
            "package.json",
            &manifest.replace(r#""./v":"./good"#, r#""./v":"./bad"#),
        ),
        Late::PnpmLayout => write("node_modules/.modules.yaml", "{}"),
        Late::Lock => write("package-lock.json", r#"{"lockfileVersion":2}"#),
        Late::Tsconfig => write("tsconfig.json", r#"{"compilerOptions":{"baseUrl":"."}}"#),
        Late::Head => {
            crate::common::git(
                root,
                &[
                    "-c",
                    "user.name=T",
                    "-c",
                    "user.email=t@example.org",
                    "commit",
                    "-qm",
                    "next",
                    "--allow-empty",
                ],
            );
        }
        Late::Index => {
            crate::common::git(root, &["add", "x.test.mjs"]);
        }
        Late::NearerTsconfig => write("sub/tsconfig.json", "{}"),
        Late::NearerLock => write("sub/pnpm-lock.yaml", "lockfileVersion: '9.0'"),
        Late::NearerManifest => write("sub/package.json", r##"{"imports":{"#v":"./bad.cjs"}}"##),
    }
    commit(&mut j);
    let count: i64 =
        repo.read(|tx| tx.query_row("SELECT count(key) FROM test_file_keys", [], |r| r.get(0)));
    assert_eq!(count, 0, "{change:?}");
    j.retire().unwrap();
    if matches!(change, Late::Imports | Late::Exports | Late::NearerManifest) {
        let mut cold = repo.start("cold");
        ready(&mut cold);
        assert_ne!(before["sub/1.test.mjs"], keys(&cold)["sub/1.test.mjs"]);
        cold.retire().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn manifest_after_confirmation_must_not_keep_old_keys() {
    late(Late::Imports);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn exports_after_confirmation_must_not_keep_old_keys() {
    late(Late::Exports);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn shared_inputs_after_confirmation_must_not_keep_old_keys() {
    for change in [
        Late::Lock,
        Late::PnpmLayout,
        Late::Tsconfig,
        Late::Head,
        Late::NearerManifest,
        Late::NearerTsconfig,
        Late::NearerLock,
        Late::Index,
    ] {
        late(change);
    }
}
