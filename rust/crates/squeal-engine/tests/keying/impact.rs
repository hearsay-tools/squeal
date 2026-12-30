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
        .insert("inputs", object! {"a"=>array!["**/*.txt","!skip*"]});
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
    let addition = t.stage();
    assert_eq!(
        i.impact(&t.ledger, &addition).unwrap().affected,
        [file("a")]
    );
    t.accept(addition);
    let j = t.index();
    assert_ne!(t.key(&i, "a"), t.key(&j, "a"));
    t.write("runtime", "y");
    let rewrite = t.stage();
    let impact = j.impact(&t.ledger, &rewrite).unwrap();
    assert!(impact.affected.is_empty());
    assert!(impact.invalidations.iter().any(|e| e.path == "runtime"));
    t.accept(rewrite);
    let k = t.index();
    assert_eq!(t.key(&k, "a"), t.key(&j, "a"));
    t.policy.insert("runtimeFiles",array![object!{"tests"=>array!["a"],"project"=>"app","paths"=>array!["created"],"createdByRun"=>true}]);
    let l = t.index();
    assert!(l.current(&t.ledger, &file("a")).is_none());
    t.closures[0].paths.push("created".into());
    let conflict = t.index();
    let key = conflict.get(&t.ledger, &file("a")).unwrap();
    assert_eq!(key.runtime, "");
    assert!(
        key.closure_paths(&t.ledger)
            .unwrap()
            .contains(&"created".into())
    );
}
#[test]
fn variable_presence_and_config_change_keys() {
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
fn mixed_projects_keep_verified_js_keys_in_both_orders() {
    for runner in ["pytest", "process"] {
        let mut t = Fixture::new();
        t.policy
            .insert("env", object! {"allowlist"=>array!["PATH", "NODE_ENV"]});
        let host = Identity::host(&started()).unwrap();
        t.producers[0].1 = t.producer(host.clone(), "/js/bin", "test");
        t.add("a", &[]);
        t.pass();
        let js = t.index();
        // Captured before 032-278, with this verified host and allowlist.
        assert_eq!(
            js.projects["app"].environment.hash,
            "8cc4397783d8ea6c70d27c07479518f3522a8f9756786d21f18a6bd915ea45c2"
        );
        t.add_project(
            "tools",
            runner,
            t.producer(Identity::native(), "/tools", "local"),
        );
        t.add("b", &[]);
        t.closures[1].test_file.project = "tools".into();
        t.pass();
        let b = t.closures[1].test_file.clone();
        for (js_slot, native_slot) in [(0, 1), (1, 0)] {
            let mixed = t.index();
            assert_eq!(
                mixed.projects["app"].environment,
                js.projects["app"].environment
            );
            assert_eq!(t.key(&mixed, "a"), t.key(&js, "a"));
            let native = &mixed.projects["tools"].environment;
            assert_eq!(native.descriptor.node_version, "native");
            assert_eq!(
                native.descriptor.env_hash,
                squeal_keys::digest::sha256_text(r#"[["NODE_ENV","local"],["PATH","/tools"]]"#)
            );
            let key = &mixed.get(&t.ledger, &b).unwrap().key;
            for (path, mode) in [("/other", "local"), ("/tools", "other")] {
                t.producers[native_slot].1 = t.producer(Identity::native(), path, mode);
                let changed = t.index();
                assert_ne!(key, &changed.get(&t.ledger, &b).unwrap().key);
                assert_eq!(t.key(&changed, "a"), t.key(&js, "a"));
            }
            t.producers[native_slot].1 = t.producer(Identity::native(), "/tools", "local");
            t.producers[js_slot].1 = t.producer(host.clone(), "/other", "test");
            let changed = t.index();
            assert_ne!(t.key(&changed, "a"), t.key(&js, "a"));
            assert_eq!(key, &changed.get(&t.ledger, &b).unwrap().key);
            t.producers[js_slot].1 = t.producer(host.clone(), "/js/bin", "test");
            t.environments.reverse();
            t.producers.reverse();
            t.closures.reverse();
        }
        // Binding is by project, not by position in the discovery vector.
        t.producers.reverse();
        let mixed = t.index();
        assert_eq!(t.key(&mixed, "a"), t.key(&js, "a"));
    }
}

#[test]
fn every_environment_requires_exactly_one_matching_producer_before_publication() {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.pass();
    let prior = t.index();
    let app = t.producers.pop().unwrap();
    assert!(t.refresh().is_err());
    assert!(prior.current(&t.ledger, &file("a")).is_none());
    t.producers.push(("other".into(), app.1.clone()));
    assert!(t.refresh().is_err());
    t.producers.push(app.clone());
    assert!(t.refresh().is_err());
    t.producers[0] = app;
    assert!(t.refresh().is_err());
    t.producers.pop();
    t.add_project("tools", "pytest", t.producers[0].1.clone());
    assert!(t.refresh().is_err()); // Even without any test files.
    t.producers[1].1 = t.producer(Identity::native(), "/tools", "local");
    let mixed = t.index();
    assert!(mixed.projects["app"].environment.descriptor.ci);
    assert!(!mixed.projects["tools"].environment.descriptor.ci);
    t.producers[0].1.identity = Identity::native();
    assert!(t.refresh().is_err());
}

#[test]
fn only_local_js_hosts_must_agree_on_the_machine() {
    let mut t = Fixture::new();
    t.add_project("other", "jest", t.producers[0].1.clone());
    t.pass();
    let mut different = started();
    different.host.node_version = "v26.1.0".into();
    t.producers[1].1.identity = Identity::host(&different).unwrap();
    assert!(t.refresh().is_err());
    t.producers[1].1.identity = Identity::container("v26.1.0", "linux", "arm64").unwrap();
    let js = t.index();
    assert_eq!(
        js.projects["other"].environment.descriptor.node_version,
        "v26.1.0"
    );
    t.environments[1].runner.runner_name = "process".into();
    assert!(t.refresh().is_err());
    t.producers[1].1.identity = Identity::container("native", "linux", "arm64").unwrap();
    let native = t.index();
    assert_eq!(
        native.projects["other"].environment.descriptor.arch,
        "arm64"
    );
    t.environments[1].runner.runner_name = "jest".into();
    assert!(t.refresh().is_err());
    for (version, platform, arch) in [
        ("vbad", "linux", "arm64"),
        ("native", "", "x64"),
        ("v26.1.0", "linux", "amd64"),
    ] {
        assert!(Identity::container(version, platform, arch).is_err());
    }
}
