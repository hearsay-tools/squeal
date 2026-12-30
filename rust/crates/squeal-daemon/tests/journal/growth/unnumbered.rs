//! 032-1199: a refresh can change a key even without a numbered revision.
use super::*;
use crate::common::git;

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
        if i % 2 == 1 {
            let entry = repo
                .root
                .join(format!(".build/listed/entry{}", random.below(3)));
            if entry.exists() {
                fs::remove_file(entry).unwrap();
            } else {
                fs::write(entry, "new").unwrap();
            }
            readers.push("2.test.mjs".into());
        }
        fs::write(repo.root.join(".build/output.js"), "same.js").unwrap();
        for _ in 0..random.below(3) {
            let name = format!("{}.test.mjs", 3 + random.below(FILES - 3));
            fs::write(repo.root.join(&name), PASS).unwrap();
            readers.push(name);
        }
        readers.sort();
        readers.dedup();
        let affected = observe(&mut own);
        if readers.len() > FILES / 4 {
            assert_eq!(affected.len(), FILES);
        } else {
            assert_eq!(affected, readers);
        }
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

#[test]
#[ignore = "requires paired Node executables"]
fn commits_preserve_unchanged_inputs() {
    let repo = builds();
    let mut own = start(&repo);
    let mut random = Random::seeded(1200);
    for i in 0..6 {
        if i % 2 == 1 {
            let name = format!("{}.test.mjs", 3 + random.below(FILES - 3));
            own.edit(&name, &format!("{PASS}\n// {i}"));
            own.current();
        }
        let before = keys(&own);
        let previous = own.j.engine().ledger().head().unwrap().head.clone();
        git(&repo.root, &["commit", "--allow-empty", "-qam", "next"]);
        assert_eq!(observe(&mut own), Vec::<String>::new());
        assert_ne!(own.j.engine().ledger().head().unwrap().head, previous);
        own.proven();
        own.current();
        assert_eq!(before, keys(&own));
        own.j.retire().unwrap();
        own.j = repo.start(&format!("cold{i}"));
        own.current();
        own.proven();
        assert_eq!(before, keys(&own));
    }
    own.j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn switched_branch_new_membership_and_late_commit_stay_broad() {
    let repo = builds();
    let mut own = start(&repo);
    git(&repo.root, &["checkout", "-qb", "side"]);
    git(&repo.root, &["commit", "--allow-empty", "-qm", "next"]);
    assert_eq!(observe(&mut own).len(), FILES);
    own.current();
    git(&repo.root, &["add", "-f", ".build/output.js"]);
    git(&repo.root, &["commit", "-qm", "tracked"]);
    assert_eq!(observe(&mut own).len(), FILES);
    own.current();
    git(&repo.root, &["commit", "--allow-empty", "-qm", "next"]);
    own.j.engine_mut().reconcile();
    own.j.engine_mut().step(1, 1000).unwrap();
    assert!(own.j.engine().pending_withdrawal().is_some());
    git(&repo.root, &["commit", "--allow-empty", "-qm", "late"]);
    assert!(commit(&mut own.j).is_empty());
    assert_eq!(own.without_key().len(), FILES);
    own.j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn one_listing_moves() {
    let repo = builds();
    let mut own = start(&repo);
    for commit in [false, true] {
        let before = keys(&own);
        fs::write(repo.root.join(format!(".build/listed/{commit}")), "new").unwrap();
        if commit {
            git(&repo.root, &["commit", "--allow-empty", "-qm", "next"]);
        }
        assert_eq!(observe(&mut own), ["2.test.mjs"]);
        own.proven();
        own.current();
        let after = keys(&own);
        assert_ne!(before["2.test.mjs"], after["2.test.mjs"]);
        own.j.retire().unwrap();
        own.j = repo.start(&format!("cold{commit}"));
        own.current();
        assert_eq!(after, keys(&own));
    }
    own.j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn uncertain_listing_stays_broad() {
    let repo = builds();
    let mut own = start(&repo);
    let dir = repo.root.join(".build/listed");
    fs::rename(&dir, repo.root.join(".build/old")).unwrap();
    fs::create_dir(&dir).unwrap();
    assert_eq!(observe(&mut own).len(), FILES);
    own.current();
    std::os::unix::fs::symlink("../output.js", dir.join("link")).unwrap();
    assert_eq!(observe(&mut own).len(), FILES);
    own.j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn withdraw_every_reader_but_do_not_narrow_two_directories_or_a_glob() {
    for glob in [false, true] {
        let repo = builds();
        let other = repo.root.join(".build/second");
        fs::create_dir(&other).unwrap();
        repo.fault_db().execute(
            "UPDATE meta SET value=? WHERE key='observed.app'",
            [r#"{"1.test.mjs":[".build/second/"],"2.test.mjs":[".build/listed/"],"3.test.mjs":[".build/listed/"]}"#],
        ).unwrap();
        if glob {
            repo.fault_db()
                .execute(
                    "INSERT INTO meta(key,value) VALUES ('globListings.app',?)",
                    [r#"{"4.test.mjs":[".build/listed/"]}"#],
                )
                .unwrap();
        }
        let mut own = start(&repo);
        fs::write(repo.root.join(".build/listed/one"), "new").unwrap();
        if !glob {
            assert_eq!(observe(&mut own), ["2.test.mjs", "3.test.mjs"]);
            own.current();
            fs::write(repo.root.join(".build/listed/two"), "new").unwrap();
            fs::write(other.join("two"), "new").unwrap();
        }
        assert_eq!(observe(&mut own).len(), FILES);
        own.proven();
        own.j.retire().unwrap();
    }
}
