use super::*;
const FILES: &[(&str, &str)] = &[
    ("package.json", "{}"),
    ("package-lock.json", "{}"),
    ("src/a", "a"),
    ("test/a", "t"),
];
fn install(h: &mut TreeHost) -> bool {
    h.install(&tools(h.root()), &mut |_| {}, None).unwrap().ran
}
fn leftovers(r: &Path) {
    for p in [
        "test/generated",
        "coverage/x",
        "results/log",
        "../tmp/junk/file",
        "../tmp/coverage/one/out",
        "../runs/999999999-old/log",
        "pkg/node_modules/dep",
        ".git/HEAD",
    ] {
        put(r, p, "x")
    }
}

#[test]
fn clean_attach_dirty_end_crash_and_switch_have_distinct_cleanup_rules() {
    let d = tempdir().unwrap();
    let state = d.path().join("squeal/trees/repo");
    let r = state.join("root");
    let mut a = host(&r);
    script(
        &state.join("bin/npm"),
        "echo ran >> ../installs; mkdir -p node_modules/dep",
    );
    attach(&mut a, "A", FILES);
    assert!(install(&mut a));
    assert!(!install(&mut a));
    leftovers(&r);
    assert!(attach(&mut host(&r), "A", FILES).is_empty());
    assert!(r.join("test/generated").exists());
    a.mark_dirty().unwrap();
    assert!(a.held());
    assert_eq!(a.sweep_dirty().unwrap(), 5);
    assert!(!r.join("coverage").exists());
    assert!(state.join("tmp/coverage/one/out").exists());
    assert!(state.join("runs/999999999-old").exists());
    assert!(!install(&mut a));
    let mut sibling = host(&r);
    a.mark_dirty().unwrap();
    leftovers(&r);
    put(&r, "src/a", "changed");
    fs::remove_file(r.join("test/a")).unwrap();
    let entries: Vec<_> = FILES.iter().map(|(p, b)| file(p, b).0).collect();
    assert_eq!(
        host(&r)
            .tree(&entries, Some(&claimant("A")))
            .unwrap()
            .missing,
        names(&["src/a", "test/a"])
    );
    assert_eq!(
        attach(&mut sibling, "A", FILES),
        names(&["src/a", "test/a"])
    );
    assert!(a.held());
    assert!(!install(&mut sibling));
    assert!(state.join("tmp/coverage/one/out").exists());
    let mut b = host(&r);
    attach(&mut b, "B", FILES);
    assert!(!install(&mut b));
    assert!(!a.held());
    leftovers(&r);
    put(&r, "src/a", "changed");
    let live = format!("runs/{}-live/log", std::process::id());
    put(&state, &live, "run");
    assert_eq!(attach(&mut a, "A", FILES), names(&["src/a"]));
    assert!(!state.join("installed.json").exists());
    assert!(install(&mut a));
    for kept in [
        "root/pkg/node_modules/dep",
        "root/.git/HEAD",
        "tmp/coverage",
        &live,
    ] {
        assert!(state.join(kept).exists(), "{kept}")
    }
    for gone in [
        "root/coverage",
        "tmp/coverage/one",
        "tmp/junk",
        "runs/999999999-old",
    ] {
        assert!(!state.join(gone).exists(), "{gone}")
    }
    assert_eq!(
        fs::read_to_string(state.join("installs")).unwrap(),
        "ran\nran\n"
    );
}

#[test]
fn repeated_sweeps_merge_siblings_and_drop_modified_or_removed_entries() {
    let d = tempdir().unwrap();
    let r = d.path().join("root");
    let mut a = host(&r);
    let mut b = host(&r);
    attach(&mut a, "A", FILES);
    let mut more = FILES.to_vec();
    more.extend([("src/b", "b"), ("src/c", "c")]);
    attach(&mut b, "A", &more);
    for _ in 0..2 {
        a.mark_dirty().unwrap();
        a.sweep_dirty().unwrap();
        assert!(r.join("src/b").exists());
        assert!(host(&r).unsynced(&names(&["src/b", "src/c"])).is_empty())
    }
    a.mark_dirty().unwrap();
    put(&r, "src/b", "changed");
    fs::remove_file(r.join("src/c")).unwrap();
    a.sweep_dirty().unwrap();
    assert_eq!(attach(&mut b, "A", &more), names(&["src/b", "src/c"]));
}

#[test]
fn lost_hold_is_terminal_before_writes_installs_setup_and_dirty_marks() {
    let d = tempdir().unwrap();
    let r = d.path().join("root");
    let mut a = host(&r);
    let mut unowned = host(&r);
    unowned.tree(&[], None).unwrap();
    attach(&mut a, "A", FILES);
    attach(&mut host(&r), "B", FILES);
    assert!(unowned.held());
    assert!(!a.held());
    assert!(
        unowned
            .mark_dirty()
            .unwrap_err()
            .to_string()
            .contains("needs a tree attached")
    );
    let record = fs::read(d.path().join("files.json")).unwrap();
    let mut write = pack_files(&[file("src/a", "bad")]);
    write.removed = names(&["package.json"]);
    for err in [
        a.write(&write).unwrap_err(),
        a.install(&tools(&r), &mut |_| {}, None).unwrap_err(),
        a.setup("setup", &mut |_| {}, None).unwrap_err(),
        a.mark_dirty().unwrap_err(),
        a.sweep_dirty().unwrap_err(),
    ] {
        assert!(matches!(err, HostError::HostEnds(_)));
        assert!(err.to_string().contains("owner.json names B"))
    }
    assert_eq!(fs::read(d.path().join("files.json")).unwrap(), record);
    assert_eq!(fs::read_to_string(r.join("src/a")).unwrap(), "a");
    assert!(r.join("package.json").exists());
    put(d.path(), "owner.json", r#"{"worktreeId":"","taking":"C"}"#);
    assert!(
        a.write(&write)
            .unwrap_err()
            .to_string()
            .contains("a hand-over in progress")
    );
}
