//! Offline fixture from tree-install.test.ts. Supply a local, standalone
//! pnpm, not a Corepack shim which could try to fetch a version in CI.
use squeal_remote::{
    blob_cache::installed_fingerprint,
    package_manager::{ManagerPlace, host_tools},
    tree_install::{InstallPlace, install_tree},
};
use squeal_worktree::WorktreeEnv;
use std::{fs, os::unix::fs::symlink, path::Path, process::Command};

#[test]
fn offline_pnpm_restored_link_or_legacy_record_repairs_just_once() {
    let Some(pnpm) = std::env::var_os("SQUEAL_TEST_PNPM") else {
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let root = base.join("root");
    let bin = base.join("bin");
    fs::create_dir(&bin).unwrap();
    fs::create_dir(&root).unwrap();
    symlink(pnpm, bin.join("pnpm")).unwrap();
    let mut path = bin.into_os_string();
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap());
    let env = WorktreeEnv::new(
        root.clone(),
        base.into(),
        base.into(),
        base.join("git"),
        None,
        [
            ("PATH".into(), path),
            ("npm_config_offline".into(), "true".into()),
        ]
        .into(),
    )
    .unwrap();
    fs::create_dir(base.join("package")).unwrap();
    fs::write(
        base.join("package/package.json"),
        r#"{"name":"dep","version":"1.0.0"}"#,
    )
    .unwrap();
    let run = |file: &str, args: &[&str]| {
        let answer = Command::new(file)
            .args(args)
            .env_clear()
            .envs(env.vars())
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(answer.status.success(), "{answer:?}");
    };
    run("tar", &["-czf", "dep.tgz", "-C", "..", "package"]);
    fs::write(
        root.join("package.json"),
        r#"{"name":"app","dependencies":{"dep":"file:dep.tgz"}}"#,
    )
    .unwrap();
    fs::write(
        root.join("pnpm-workspace.yaml"),
        "storeDir: ../store\ncacheDir: ../cache\nstateDir: ../state\n",
    )
    .unwrap();
    run("pnpm", &["install", "--offline", "--lockfile-only"]);
    let locks = [("pnpm-lock.yaml", "id")].into_iter().collect();
    let record = base.join("installed.json");
    let install = || {
        install_tree(InstallPlace {
            manager: ManagerPlace {
                env: &env,
                tools: &host_tools(Path::new("/bin/node")),
                managers: &base.join("pm"),
                output: &mut |_| {},
                cancelled: None,
            },
            record: &record,
            locks: &locks,
            keep_modules: false,
            on_path: &mut |_| {},
        })
        .unwrap()
    };
    assert!(install().ran);
    let healthy = installed_fingerprint(&root).unwrap();
    assert_ne!(healthy, "none");
    for (legacy, moved) in [(true, true), (true, false), (false, true)] {
        if legacy {
            fs::write(
                &record,
                r#"{"locks":{"pnpm-lock.yaml":"id"},"modules":true}"#,
            )
            .unwrap();
        }
        if moved {
            run(
                "node",
                &[
                    "-e",
                    r#"const later=new Date(Date.now()+86400000);require('node:fs').lutimesSync('node_modules/dep',later,later)"#,
                ],
            );
            assert_ne!(installed_fingerprint(&root).unwrap(), healthy);
        }
        assert!(install().again);
        assert_eq!(installed_fingerprint(&root).unwrap(), healthy);
        assert!(!install().ran);
    }
}
