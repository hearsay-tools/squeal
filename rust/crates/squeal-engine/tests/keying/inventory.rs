use super::*;

#[test]
fn closure_is_the_view_list_not_the_stability_union() {
    let mut t = Fixture::new();
    t.write("setup", "shared");
    t.environments[0]
        .runner
        .files
        .extend(["setup".into(), "env/".into()]);
    t.write("data.txt", "declared");
    t.policy.insert("inputs", array!["*.txt"]);
    t.policy.insert(
        "runtimeFiles",
        array![object! {"tests"=>array!["a"],"project"=>"app","paths"=>array!["runtime"]}],
    );
    t.add(
        "a",
        &[
            "z",
            "./",
            "\u{e000}",
            "😀",
            "a",
            "dir/",
            "node_modules/x",
            ".git",
            "./z",
        ],
    );
    t.pass();
    let index = t.index();
    let key = index.get(&t.ledger, &file("a")).unwrap();
    for name in ["setup", "bun.lock", "runtime"] {
        assert!(key.inputs.contains(&t.id(name)));
    }
    assert!(key.listings.iter().any(|(id, _)| *id == Some(t.id("env"))));
    let paths = key.closure_paths(&t.ledger).unwrap();
    assert_eq!(
        paths,
        ["./", ".git", "a", "data.txt", "dir/", "z", "😀", "\u{e000}"]
    );
    use squeal_keys::{
        files::{GitEntry, git_entry_hash},
        walk::{ViewRead, walk_view},
    };
    let project = &index.projects["app"];
    let view = walk_view(
        &project.environment.hash,
        &project.installed,
        &paths,
        |name| {
            if name.ends_with('/') {
                return t.listing.view(&t.ledger, name);
            }
            if name == ".git" {
                return ViewRead::Hash(git_entry_hash(Some(GitEntry::Directory)).unwrap());
            }
            match t.ledger.hash(t.id(name)) {
                Content::Present(hash) => ViewRead::Hash(hash.into()),
                Content::Absent => ViewRead::Absent,
                Content::Unknown => panic!("unobserved {name}"),
            }
        },
    );
    assert!(view.is_some());
    assert_eq!(view, key.view);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn pending_inventory_retries_without_the_walk_or_the_worktree() {
    use squeal_engine::{
        assembly::{Registration, Seed, WorktreeEngine, Write},
        keying::GlobListings,
    };
    use squeal_worktree::WorktreeEnv;
    use std::{
        fs,
        path::PathBuf,
        time::{Duration, Instant},
    };
    let t = Fixture::new();
    t.write(
        "squeal.config.json",
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "inputs":["*.txt"], "observe":{"runtimeInputs":false},
        "coverage":{"enabled":false}
    }"#,
    );
    t.write("b.test.mjs", "import './module.mjs';");
    t.write("module.mjs", "export default 1");
    t.write("declared.txt", "declared");
    let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    let root = t.env.root();
    let temp = root.join("tmp");
    fs::create_dir(&temp).unwrap();
    let env = WorktreeEnv::new(
        root.into(),
        temp,
        root.into(),
        "/usr/bin/git".into(),
        Some(node.clone()),
        [(
            "PATH".into(),
            squeal_worktree::path_first(&node, None).unwrap(),
        )]
        .into(),
    )
    .unwrap();
    let reg = Registration::new(
        env,
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        )
        .into(),
        "retry".into(),
    );
    let seed = Seed {
        globs: vec![GlobListings {
            project: "app".into(),
            module: "module.mjs".into(),
            listings: vec!["dir/".into()],
        }],
        ..Seed::default()
    };
    let mut engine = WorktreeEngine::start(reg, seed, 0).unwrap();
    assert!(engine.inventory_globs().is_err());
    let start = Instant::now();
    loop {
        engine.step(0, 1000).unwrap();
        assert!(
            start.elapsed() < Duration::from_secs(12) && engine.control().problem.is_none(),
            "{:?}",
            engine.status()
        );
        if let Some((token, write)) = engine.pending() {
            if matches!(write, Write::Inventory(_)) {
                break;
            }
            engine.ack(token).unwrap();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let capture = |engine: &WorktreeEngine| {
        let Some((token, Write::Inventory(index))) = engine.pending() else {
            panic!("lost inventory");
        };
        let f = engine.inventory_files().next().unwrap();
        let key = index.get(engine.ledger(), &f).unwrap();
        (
            token,
            key.closure_paths(engine.ledger()).unwrap(),
            engine.inventory_globs().unwrap(),
        )
    };
    let before = capture(&engine);
    assert_eq!(
        before.1,
        ["b.test.mjs", "declared.txt", "dir/", "module.mjs"]
    );
    assert!(
        before.2.is_empty(),
        "already stored, not a local glob report"
    );
    assert!(engine.ack(before.0 + 1).is_err());
    let parked = root.with_extension("parked");
    fs::rename(root, &parked).unwrap();
    let retry = capture(&engine);
    fs::rename(parked, root).unwrap();
    assert_eq!(retry, before);
    engine.ack(before.0).unwrap();
    assert!(engine.inventory_globs().is_err());
    engine.shutdown().unwrap();
}
