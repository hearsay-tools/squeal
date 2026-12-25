use crate::{
    common::git,
    engine::{end, settings, wait},
};
use squeal_daemon::{
    registration::{Handle, Owners},
    scratch::Scratch,
    writer::Writers,
};
use squeal_engine::outcomes::{Check, Outcome};
use squeal_scheduler::capacity::Capacity;
use squeal_store::StoreKind;
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command, time::Duration};

fn test_file(root: &Path, name: &str, body: &str) {
    fs::write(
        root.join(format!("{name}.test.mjs")),
        format!(
            r#"import test from 'node:test';
import {{ appendFileSync }} from 'node:fs';
appendFileSync(new URL('../{name}.count', import.meta.url), 'x');
test('{name}', () => {{ {body} }});"#
        ),
    )
    .unwrap();
}

fn settled(handle: &Handle, counts: &impl Fn() -> [String; 2], expected: [&str; 2]) {
    wait(|| {
        assert_eq!(counts(), expected);
        let status = handle.status(true, end()).unwrap().detail.unwrap();
        status.ready
            && !status.running
            && status.files.len() == 2
            && status.files.iter().all(|f| f.current)
    });
    assert_eq!(counts(), expected);
    for f in handle.status(true, end()).unwrap().detail.unwrap().files {
        let known = f.known.unwrap();
        let test = known
            .states
            .iter()
            .find(|s| matches!(s.check, Check::Test(_)))
            .unwrap();
        if f.file.path == "fail.test.mjs" {
            assert_eq!(test.outcome, Outcome::Fail);
            assert!(
                test.summary
                    .as_ref()
                    .unwrap()
                    .to_string_lossy()
                    .contains("cutover-red")
            );
        } else {
            assert_eq!(test.outcome, Outcome::Pass);
        }
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn real_typescript_store_is_current_without_rerunning_either_file() {
    // Keep the daemon socket below the platform path limit even in a long TMPDIR.
    let tmp = tempfile::tempdir_in("/tmp").unwrap();
    let base = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&base, fs::Permissions::from_mode(0o700)).unwrap();
    let root = base.join("repo");
    fs::create_dir(&root).unwrap();
    git(&root, &["init", "-q"]);
    let mut config = settings(&root);
    config.env.insert(
        "PATH".into(),
        squeal_worktree::path_first(&config.node, Some("/usr/bin:/bin".as_ref())).unwrap(),
    );
    // Slow files do not get TS's automatic second run for a new failure.
    // They start on a busy machine too: the default looks at the load again only after 15 s.
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    fs::write(
        root.join("squeal.config.json"),
        format!(
            r#"{{
        "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
        "slow":{{"include":["fail.test.mjs"],"maxDeferMs":0}},"coverage":{{"enabled":false}},
        "baseline":{{"onStart":"lookup-then-run-missing"}}
    }}"#
        ),
    )
    .unwrap();
    fs::create_dir(root.join("node_modules")).unwrap();
    test_file(&root, "pass", "");
    test_file(&root, "fail", "throw Error('cutover-red');");
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "init"]);
    for var in [
        "HOME",
        "TMPDIR",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
    ] {
        config.env.insert(var.into(), base.clone().into());
    }
    let cli = |args: &[&str]| {
        Command::new(&config.node)
            .current_dir(&root)
            .env_clear()
            .envs(&config.env)
            .arg(&config.bundle)
            .args(args)
            .output()
            .unwrap()
    };
    let start = cli(&["start"]);
    let status = cli(&[
        "status",
        "--wait",
        "15000",
        "pass.test.mjs",
        "fail.test.mjs",
    ]);
    let stop = cli(&["stop"]);
    assert!(start.status.success(), "{start:?}");
    assert_eq!(status.status.code(), Some(1), "{status:?}");
    assert!(stop.status.success(), "{stop:?}");
    let counts = || {
        ["pass", "fail"].map(|name| fs::read_to_string(base.join(format!("{name}.count"))).unwrap())
    };
    assert_eq!(counts(), ["x", "x"]);

    let scratch = Scratch::ensure_live(&root).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let pool = Owners::new(
        scratch,
        writers.writer(StoreKind::Main),
        Capacity::new(1.try_into().unwrap(), 2.try_into().unwrap()),
        base.clone(),
        Duration::from_secs(30),
    )
    .unwrap();
    let handle = pool.start(config).unwrap();
    settled(&handle, &counts, ["x", "x"]);
    test_file(&root, "pass", "return 1;");
    wait(|| counts()[0] == "xx");
    settled(&handle, &counts, ["xx", "x"]);
    assert!(!handle.retire(end()).unwrap().failed);
    writers.close().unwrap();
    assert_eq!(counts(), ["xx", "x"]);
}
