use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn force_reruns_settled_key_without_an_edit() {
    let t = Scratch::new("forced");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let first = result(&mut e, 0);
    let files = [first.files[0].file.clone()];
    assert!(e.status().files[0].current);
    e.request(&files, 5000).unwrap();
    assert_eq!(e.status().files[0].phase, Some(Phase::Settled));
    e.request_forced(&files, 5000).unwrap();
    assert_eq!(e.status().files[0].phase, Some(Phase::Queued));
    e.reconcile(); // A cache hit at republication cannot satisfy this request.
    let second = result(&mut e, 0);
    assert_ne!(first.seq, second.seq);
    assert_eq!(first.files[0].key, second.files[0].key);
    assert_eq!(second.files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

use squeal_engine::assembly::kit::{Change, Distance};

fn ready(e: &mut WorktreeEngine) {
    e.hold_until(Some(u64::MAX));
    until(|| {
        assert!(pump(e, 0).is_none());
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        e.control().ready
    });
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn same_stat_changes_hash_and_direct_and_transitive_readers() {
    let t = Scratch::new("same-stat");
    t.write("mid.mjs", "export {default} from './n.mjs'");
    t.write("b.test.mjs", "import './mid.mjs'");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.enable_kit();
    ready(&mut e);
    let files = e.kit().listed.clone();
    assert_eq!(files.len(), 2);
    let old = e.status();
    let leaf = t.0.join("repo/n.mjs");
    let time = leaf.metadata().unwrap().modified().unwrap();
    t.write("n.mjs", "export default 2;");
    fs::File::options()
        .write(true)
        .open(leaf)
        .unwrap()
        .set_modified(time)
        .unwrap();
    e.kit_edit("n.mjs", Change::Change).unwrap();
    ready(&mut e);
    let kit = e.kit();
    let edit = kit.edit.as_ref().unwrap();
    assert_eq!(edit.invalidated.len(), 1);
    assert_eq!(edit.same_stat(), Some(true));
    assert_eq!(edit.hash_changed(), Some(true));
    for file in files {
        let closure = &kit.closures[&file];
        assert!(closure.held.iter().any(|p| p == "n.mjs"));
        assert!(closure.keyed.iter().any(|p| p == "n.mjs"));
        assert_eq!(
            edit.affected(&file),
            if file.path == "a.test.mjs" {
                Distance::Direct
            } else {
                Distance::Transitive
            }
        );
        assert!(!edit.recreated(&file.project));
    }
    for (before, after) in old.files.iter().zip(e.status().files) {
        assert_ne!(before.key, after.key);
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn ignored_lockless_package_reaches_by_import_and_runs_fresh() {
    let t = Scratch::new("lockless");
    fs::create_dir_all(t.0.join("repo/node_modules/dep")).unwrap();
    t.write(".gitignore", "node_modules/\n");
    t.write(
        "node_modules/dep/package.json",
        r#"{"name":"dep","main":"index.js"}"#,
    );
    let path = "node_modules/dep/index.js";
    t.write(path, "module.exports = 1");
    t.write("a.test.mjs", "import test from 'node:test';import n from 'dep';test('works',()=>{if(n!==1)throw Error('wrong')})");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.enable_kit();
    let first = result(&mut e, 0);
    let file = &first.files[0].file;
    let run = e.take_kit_run().unwrap();
    assert_eq!(run.file(file).unwrap().results[0].outcome, "pass");
    assert!(e.take_kit_run().is_none());
    t.write(path, "module.exports = 2");
    e.kit_edit(path, Change::Change).unwrap();
    ready(&mut e);
    let closure = &e.kit().closures[file];
    assert!(
        closure
            .imports
            .iter()
            .any(|i| i.from.is_empty() && i.name == "dep")
    );
    assert_eq!(e.status().files[0].key, first.files[0].key);
    e.request_forced(std::slice::from_ref(file), 5000).unwrap();
    e.hold_until(None);
    result(&mut e, 0);
    let run = e.take_kit_run().unwrap();
    let raw = run.file(file).unwrap();
    assert_eq!(run.end().unwrap(), "completed");
    assert!(raw.completed && !raw.file_error);
    assert_eq!(raw.results[0].full_name, "works");
    assert_eq!(raw.results[0].outcome, "fail");
    e.shutdown().unwrap();
}

#[test]
fn external_install_rechecks_the_native_environment_without_invalidating_paths() {
    let t = Scratch::new("external");
    python(&t);
    let venv = t.0.join("venv");
    let local = t.0.join("repo/.venv");
    let site = venv.join(python::site(&t).strip_prefix(&local).unwrap());
    fs::rename(local, &venv).unwrap();
    let project = object! {"name"=>"py", "include"=>array!["test_sample.py"], "python"=>venv.join("bin/python").to_str().unwrap()};
    t.write(
        "squeal.config.json",
        &object! {"pytest"=>array![project]}.to_string(),
    );
    let path = site.join("dep.py");
    fs::write(&path, "value = 1\n").unwrap();
    let dist = site.join("dep-1.dist-info");
    fs::create_dir(&dist).unwrap();
    fs::write(dist.join("METADATA"), "Name: dep\nVersion: 1\n").unwrap();
    let mut e = WorktreeEngine::start(native::registration(&t), Seed::default(), 0).unwrap();
    e.enable_kit();
    ready(&mut e);
    let key = e.status().files[0].key.clone();
    fs::write(&path, "value = 2\n").unwrap();
    fs::rename(dist, site.join("dep-2.dist-info")).unwrap();
    fs::write(
        site.join("dep-2.dist-info/METADATA"),
        "Name: dep\nVersion: 2\n",
    )
    .unwrap();
    e.kit_edit(path.to_str().unwrap(), Change::Change).unwrap();
    ready(&mut e);
    let edit = e.kit().edit.as_ref().unwrap();
    assert!(edit.recreated("py"));
    assert!(edit.impact.is_empty() && edit.invalidated.is_empty());
    assert_ne!(key, e.status().files[0].key);
    e.shutdown().unwrap();
}

#[test]
fn a_later_raw_report_does_not_inherit_the_keyed_union() {
    let t = Scratch::new("growth");
    python(&t);
    t.write("hidden.py", "value = 1\n");
    t.write("test_sample.py", "import importlib\ndef test_sample():\n    name = 'hidden'\n    assert importlib.import_module(name).value == 1\n");
    let mut e = WorktreeEngine::start(native::registration(&t), Seed::default(), 0).unwrap();
    e.enable_kit();
    let first = result(&mut e, 0);
    let file = &first.files[0].file;
    let run = e.take_kit_run().unwrap();
    assert!(run.file(file).unwrap().observed.contains(&"hidden.py"));
    t.write("test_sample.py", "def test_sample(): pass\n");
    e.kit_edit("test_sample.py", Change::Change).unwrap();
    result(&mut e, 0);
    let later = e.take_kit_run().unwrap();
    let raw = later.file(file).unwrap();
    assert!(raw.completed && !raw.observed.contains(&"hidden.py"));
    let closure = &e.kit().closures[file];
    assert!(closure.keyed.iter().any(|p| p == "hidden.py"));
    assert!(!closure.held.iter().any(|p| p == "hidden.py"));
    e.shutdown().unwrap();
}
