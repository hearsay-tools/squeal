use super::*;
use squeal_wire::runner::ModuleGlobs;

#[test]
fn directory_only_moves_invalidate_even_at_the_same_revision() {
    let mut t = Fixture::new();
    t.write(".gitignore", "folder/*\n");
    t.add("a", &["module"]);
    t.add("b", &["module"]);
    t.add("other", &[]);
    t.closures[0].globs = Some(vec![ModuleGlobs {
        path: "module".into(),
        directories: vec!["folder".into()],
        recursive: vec![],
    }]);
    t.pass();
    let i = t.index();
    t.write("folder/ignored", "name");
    let pass = t.stage();
    assert!(pass.revision().number().is_none());
    let impact = i.impact(&t.ledger, &pass).unwrap();
    assert_eq!(impact.listing_readers, [file("a"), file("b")]);
    assert_eq!(impact.affected, impact.listing_readers);
    assert_eq!(impact.invalidations[0].path, "folder/");
    t.accept(pass);
    let j = t.index();
    assert_ne!(t.key(&i, "a"), t.key(&j, "a"));
    assert_eq!(t.key(&i, "other"), t.key(&j, "other"));
}
#[test]
fn recursive_module_glob_expands_on_an_addition_below_an_empty_directory() {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.closures[0].globs = Some(vec![ModuleGlobs {
        path: "a".into(),
        directories: vec!["data".into()],
        recursive: vec!["data".into()],
    }]);
    std::fs::create_dir_all(t.env.root().join("data/empty")).unwrap();
    t.pass();
    let i = t.index();
    t.write("data/empty/new", "new");
    let p = t.stage();
    assert_eq!(
        i.impact(&t.ledger, &p).unwrap().listing_readers,
        [file("a")]
    );
    t.accept(p);
    assert!(t.refresh().unwrap().is_none());
    let j = t.index();
    assert_eq!(j.get(&t.ledger, &file("a")).unwrap().listings.len(), 2);
    assert_ne!(t.key(&i, "a"), t.key(&j, "a"));
}
#[test]
fn observed_and_startup_growth_is_registered_before_lookup() {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.add("b", &[]);
    t.write(".gitignore", "read\nstartup\n");
    t.write("read", "runtime");
    t.write("startup", "module");
    t.policy.insert("observe", object! {"runtimeInputs"=>false});
    t.environments[0].observed_loads = true;
    t.pass();
    let first = t.index();
    t.keying.learn(&mut t.ledger,&object!{"observed"=>array![object!{"testFile"=>file("a").json(),"paths"=>array!["read","later"],"directories"=>array!["empty"]}]}).unwrap();
    assert!(t.refresh().unwrap().is_none());
    let second = t.index();
    assert_ne!(t.key(&first, "a"), t.key(&second, "a"));
    assert_eq!(t.key(&first, "b"), t.key(&second, "b"));
    assert!(
        second
            .get(&t.ledger, &file("a"))
            .unwrap()
            .inputs
            .contains(&t.id("later"))
    );
    t.keying.learn(&mut t.ledger,&object!{"environmentObserved"=>array![object!{"project"=>"app","paths"=>array!["startup"]}]}).unwrap();
    let third = t.index();
    assert_ne!(t.key(&second, "b"), t.key(&third, "b"));
}
#[test]
fn declared_inputs_are_ordered_per_rule_and_do_not_leak_ignored_extras() {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.add("b", &["ignored.txt"]);
    t.write(".gitignore", "ignored.txt\n");
    t.write("ignored.txt", "ignored");
    t.write("skip.txt", "no");
    t.policy
        .insert("inputs", object! {"a"=>array!["*.txt","!skip*"]});
    t.pass();
    let i = t.index();
    assert!(
        !i.get(&t.ledger, &file("a"))
            .unwrap()
            .inputs
            .contains(&t.id("ignored.txt"))
    );
    t.write("new.txt", "yes");
    let p = t.stage();
    assert_eq!(i.impact(&t.ledger, &p).unwrap().affected, [file("a")]);
    t.accept(p);
    let j = t.index();
    assert_ne!(t.key(&i, "a"), t.key(&j, "a"));
    assert_eq!(t.key(&i, "b"), t.key(&j, "b"));
    t.write("skip.txt", "new");
    t.pass();
    let k = t.index();
    assert_eq!(t.key(&j, "a"), t.key(&k, "a"));
}
#[test]
fn runtime_absence_changes_the_key_but_not_its_bytes_and_unmade_cannot_complete() {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.policy.insert(
        "runtimeFiles",
        array![object! {"tests"=>array!["a"],"project"=>"app","paths"=>array!["runtime"]}],
    );
    t.pass();
    let i = t.index();
    assert_eq!(
        i.get(&t.ledger, &file("a")).unwrap().runtime,
        r#"["squeal-runtime-files/1",["runtime"],{"missing":["runtime"]}]"#
    );
    t.write("runtime", "x");
    t.pass();
    let j = t.index();
    assert_ne!(t.key(&i, "a"), t.key(&j, "a"));
    t.write("runtime", "y");
    t.pass();
    let k = t.index();
    assert_eq!(t.key(&k, "a"), t.key(&j, "a"));
    t.policy.insert("runtimeFiles",array![object!{"tests"=>array!["a"],"project"=>"app","paths"=>array!["created"],"createdByRun"=>true}]);
    let l = t.index();
    assert!(l.current(&t.ledger, &file("a")).is_none());
    t.closures[0].paths.push("created".into());
    assert!(t.refresh().is_err());
}
#[test]
fn variable_presence_config_and_producer_change_keys() {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.pass();
    let i = t.index();
    t.policy
        .insert("env", object! {"allowlist"=>array!["MISSING","EMPTY"]});
    let j = t.index();
    assert_ne!(t.key(&i, "a"), t.key(&j, "a"));
    assert_eq!(
        j.projects["app"].environment.descriptor.env_names,
        ["EMPTY"]
    );
    t.environments[0].runner.resolved_config = "{}".into();
    let k = t.index();
    assert_ne!(t.key(&k, "a"), t.key(&j, "a"));
    t.environments[0].runner.runner_name = "pytest".into();
    assert!(t.refresh().is_err());
}

#[test]
fn a_new_declared_member_already_named_as_absent_still_needs_ack() {
    let mut t = Fixture::new();
    t.add("a", &["later.txt"]);
    t.policy.insert("inputs", array!["*.txt"]);
    t.pass();
    let before = t.index();
    t.write("later.txt", "newly declared");
    assert!(t.refresh().unwrap().is_none());
    assert!(before.current(&t.ledger, &file("a")).is_none());
    let after = t.index();
    assert_ne!(t.key(&before, "a"), t.key(&after, "a"));
}

#[test]
fn a_failed_or_incomplete_observation_retires_selection_but_not_diff_evidence() {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.pass();
    let before = t.index();
    t.environments.clear();
    assert!(t.refresh().is_err());
    assert!(before.selection(&t.ledger, &file("a")).is_none());
    assert!(before.current(&t.ledger, &file("a")).is_none());
    assert!(before.get(&t.ledger, &file("a")).is_some());
}

#[cfg(target_os = "linux")] // APFS rejects non-UTF-8 names.
#[test]
fn unrepresentable_directory_names_never_become_empty_listings() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let mut t = Fixture::new();
    t.add("a", &["seen/"]);
    t.pass();
    let before = t.index();
    t.write("seen/ok", "ok");
    std::fs::write(
        t.env
            .root()
            .join("seen")
            .join(OsStr::from_bytes(b"bad-\xff")),
        [],
    )
    .unwrap();
    let pass = t.stage();
    assert!(before.impact(&t.ledger, &pass).is_err());
    t.accept(pass);
    assert!(t.refresh().is_err());
}

#[test]
fn a_scope_removal_is_not_physical_absence_of_an_exact_input() {
    let mut t = Fixture::new();
    t.add("a", &["src/input"]);
    t.write("src/input", "source");
    t.pass();
    t.index();
    std::fs::rename(t.env.root().join("src"), t.env.root().join("moved")).unwrap();
    std::os::unix::fs::symlink("moved", t.env.root().join("src")).unwrap();
    t.pass();
    assert_eq!(t.ledger.hash(t.id("src/input")), Content::Absent);
    assert!(
        t.refresh().is_err(),
        "a directory link leaves scope but the input exists"
    );
}

#[test]
fn native_project_keys_are_distinct_from_host_keys_and_reject_a_js_runner() {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.pass();
    let js = t.index();
    t.identity = Identity::native();
    assert!(t.refresh().is_err());
    t.environments[0].runner.runner_name = "pytest".into();
    let native = t.index();
    assert_ne!(t.key(&native, "a"), t.key(&js, "a"));
    assert_eq!(
        native.projects["app"].environment.descriptor.node_version,
        "native"
    );
}

#[test]
fn patch_walk_tracks_links_targets_and_membership_but_not_siblings() {
    use std::{fs, os::unix::fs::symlink};
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.write("bun.lock", "lock");
    let root = t.env.root().to_owned();
    fs::create_dir_all(root.join("store/empty")).unwrap();
    fs::create_dir(root.join("patches")).unwrap();
    symlink("../redirect", root.join("patches/linked")).unwrap();
    symlink("store/empty/.", root.join("redirect")).unwrap();
    symlink("../store/file", root.join("patches/file")).unwrap();
    t.pass();
    let first = t.index();
    t.write("store/unrelated", "none");
    let p = t.stage();
    assert!(first.impact(&t.ledger, &p).unwrap().affected.is_empty());
    t.accept(p);
    for name in ["store/file", "store/empty/nested/member"] {
        let before = t.index();
        t.write(name, "patch");
        let p = t.stage();
        assert_eq!(before.impact(&t.ledger, &p).unwrap().affected, [file("a")]);
        t.accept(p);
        let after = t.index();
        assert_ne!(t.key(&before, "a"), t.key(&after, "a"));
    }
    let before = t.index();
    fs::remove_file(root.join("redirect")).unwrap();
    symlink(root.join("store/empty"), root.join("redirect")).unwrap();
    let p = t.stage();
    assert_eq!(before.impact(&t.ledger, &p).unwrap().affected, [file("a")]);
    t.accept(p);
    let after = t.index();
    assert_eq!(t.key(&before, "a"), t.key(&after, "a"));
}

#[test]
fn new_link_replacing_parent_of_an_empty_patch_target_is_a_barrier() {
    use std::{fs, os::unix::fs::symlink};
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.write("bun.lock", "lock");
    let root = t.env.root().to_owned();
    fs::create_dir_all(root.join("store/empty")).unwrap();
    symlink("store/empty", root.join("patches")).unwrap();
    t.write("elsewhere/empty/one.patch", "yes");
    t.pass();
    let before = t.index();
    fs::rename(root.join("store"), root.join("parked")).unwrap();
    symlink("elsewhere", root.join("store")).unwrap();
    let pass = t.stage();
    assert_eq!(
        before.impact(&t.ledger, &pass).unwrap().affected,
        [file("a")]
    );
    t.accept(pass);
    let after = t.index();
    assert_ne!(t.key(&before, "a"), t.key(&after, "a"));
}
