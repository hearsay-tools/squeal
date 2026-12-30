//! 032-1199: a refresh can change a key even without a numbered revision.
use super::*;

fn builds() -> Repo {
    let repo = repo();
    fs::write(repo.root.join(".gitignore"), "node_modules/\n.build/\n").unwrap();
    fs::create_dir_all(repo.root.join(".build/listed")).unwrap();
    fs::write(repo.root.join(".build/output.js"), "same.js").unwrap();
    repo.fault_db()
        .execute(
            "INSERT INTO meta(key,value) VALUES ('observed.app',?)",
            [r#"{"1.test.mjs":[".build/output.js"],"2.test.mjs":[".build/listed/"]}"#],
        )
        .unwrap();
    repo
}

fn observe(own: &mut Tree<'_>) -> Vec<String> {
    own.j.engine_mut().reconcile();
    own.j.engine_mut().step(1, 1000).unwrap();
    let (_, Write::Revision(stage)) = own.j.engine().pending().unwrap() else {
        panic!()
    };
    assert!(stage.number().is_none());
    assert!(commit(&mut own.j).is_empty());
    own.without_key()
}

fn start(repo: &Repo) -> Tree<'_> {
    let mut own = Tree {
        repo,
        root: &repo.root,
        j: repo.start("own"),
    };
    own.current();
    own
}

#[test]
#[ignore = "requires paired Node executables"]
fn rewrite_in_place() {
    let repo = builds();
    let mut own = start(&repo);
    fs::write(repo.root.join(".build/output.js"), "same.js").unwrap();
    assert_eq!(observe(&mut own), ["1.test.mjs"]);
    own.j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn replacements_and_shared_touches_stay_broad() {
    let repo = builds();
    let mut own = start(&repo);
    let output = repo.root.join(".build/output.js");
    let replacement = repo.root.join(".build/new");
    fs::write(&replacement, "same.js").unwrap();
    fs::rename(&replacement, &output).unwrap();
    assert_eq!(observe(&mut own).len(), FILES);
    own.current();
    std::os::unix::fs::symlink("same.js", &replacement).unwrap();
    fs::rename(&replacement, &output).unwrap();
    assert_eq!(observe(&mut own).len(), FILES);
    own.current();
    let config = repo.root.join("squeal.config.json");
    fs::write(&config, fs::read(&config).unwrap()).unwrap();
    assert_eq!(observe(&mut own).len(), FILES);
    own.j.retire().unwrap();
}

fn keys(tree: &Tree<'_>) -> BTreeMap<String, String> {
    tree.j
        .engine()
        .status()
        .files
        .into_iter()
        .map(|f| (f.file.path, f.key))
        .collect()
}

#[test]
#[ignore = "requires paired Node executables"]
fn rebuilds_keep_only_keys_a_new_engine_confirms() {
    let repo = builds();
    let mut own = start(&repo);
    let mut random = Random::seeded(1199);
    for i in 0..8 {
        let mut kept = keys(&own);
        let mut readers = vec!["1.test.mjs".to_owned()];
        fs::write(repo.root.join(".build/output.js"), "same.js").unwrap();
        for _ in 0..random.below(3) {
            let name = format!("{}.test.mjs", 3 + random.below(FILES - 3));
            fs::write(repo.root.join(&name), PASS).unwrap();
            readers.push(name);
        }
        readers.sort();
        readers.dedup();
        let affected = observe(&mut own);
        assert_eq!(affected, readers);
        kept.retain(|name, _| !affected.contains(name));
        own.proven();
        own.current();
        let warm = keys(&own);
        own.j.retire().unwrap();
        own.j = repo.start(&format!("cold{i}"));
        own.current();
        own.proven();
        let cold = keys(&own);
        assert_eq!(warm, cold);
        for (file, key) in kept {
            assert_eq!(key, cold[&file], "step {i}: {file}");
        }
    }
    own.j.retire().unwrap();
}
