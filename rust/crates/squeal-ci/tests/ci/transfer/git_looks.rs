//! 032-1270. A pass from CI says nothing of what a test found in the repository of
//! the CI machine, so a clone takes none over that looked.
use super::*;
use squeal_ci::transfer::{Upload, export_results};

/// Of a clone that has the environment of the CI machine, so also its keys.
fn same_environment() -> ScratchStore {
    let store = store();
    let db = store.connection();
    db.execute("INSERT INTO environments VALUES('ci','{}',1)", [])
        .unwrap();
    db.execute("UPDATE worktree_environment_hashes SET hash='ci'", [])
        .unwrap();
    store
}
fn with_row(b: &Value, fields: &[(&str, Value)]) -> Value {
    let (mut b, mut file) = (b.clone(), b["testFiles"][0].clone());
    if let (Value::Object(b), Value::Object(file)) = (&mut b, &mut file) {
        for (name, value) in fields {
            file.insert(*name, value.clone());
        }
        b.insert("testFiles", array![Value::Object(file.clone())]);
    }
    b
}
/// From a Squeal that does not know the mark.
const UNSAID: (&str, Value) = ("gitKind", Value::Null);
fn count(s: &ScratchStore, table: &str) -> i64 {
    let count = format!("SELECT count(*) FROM {table}");
    s.connection().query_row(&count, [], |r| r.get(0)).unwrap()
}

#[test]
fn a_row_that_does_not_say_what_its_test_asked_of_git_is_not_stored() {
    let r = Repo::new(&[(FILE, "test")]);
    let blobs = committed_inputs(&r.root, &r.base).unwrap();
    let paths = [".git", FILE];
    let key = key("ci", &paths, &blobs, Some(DIR_HASH));
    let says = bundle(&r.base, &paths, &key);
    let old = with_row(&says, &[UNSAID]);
    let closure = object! {"paths"=>array![FILE],"method"=>METHOD,"complete"=>true};
    let observed = object! {"observed"=>array![".git"]};
    let beside = with_row(
        &says,
        &[UNSAID, ("closure", closure), ("observed", observed)],
    );
    let here = Rekeying::new("w", &r.root, Some(&blobs));
    for (b, taken) in [(&says, 1), (&old, 0), (&beside, 0)] {
        let s = same_environment();
        let counts = import_results(&s, b, options(), Some(&here)).unwrap();
        assert_eq!((counts.results as i64, held(&s, &key)), (taken, taken));
        // Nor does the next look at the import ask for it (032-1261).
        assert_eq!(count(&s, "import_rekeys"), taken);
        // The daemon takes an export over with the same rule.
        let upload = Upload::new(b.clone(), "h".into(), "imp".into(), 10).unwrap();
        let files = upload
            .batches()
            .map(|b| b["testFiles"].as_array().unwrap().len());
        assert_eq!(files.sum::<usize>() as i64, taken);
    }
}

#[test]
fn a_row_without_git_is_taken_over_from_any_export() {
    let r = Repo::new(&[(FILE, "test")]);
    let blobs = committed_inputs(&r.root, &r.base).unwrap();
    let key = key("ci", &[FILE], &blobs, None);
    let b = with_row(&bundle(&r.base, &[FILE], &key), &[UNSAID]);
    let s = same_environment();
    let here = Rekeying::new("w", &r.root, Some(&blobs));
    let counts = import_results(&s, &b, options(), Some(&here)).unwrap();
    assert_eq!((counts.results, counts.rekeyed), (1, 1));
    assert_eq!(held(&s, &key), 1);
}

/// A run here is only saved if the key has all that its test asked of `.git`. An import
/// by this version stored no row that did not say it, and one by an older Squeal did.
#[test]
fn an_export_of_a_store_says_what_it_knows() {
    let r = Repo::new(&[(FILE, "test")]);
    let b = bundle(&r.base, &[".git", FILE], "k");
    let s = store();
    import_results(&s, &b, options(), None).unwrap();
    let db = s.connection();
    db.execute_batch("INSERT INTO main.test_file_keys VALUES('w','unit','t/a.test.ts','k',1,NULL)")
        .unwrap();
    let export = || {
        let out = export_results(&s, "w", &header(&r.base)).unwrap();
        assert_eq!(out.bundle["testFiles"][0]["closure"]["paths"][0], ".git");
        out.bundle
    };
    let says = || export()["testFiles"][0]["gitKind"].as_bool();
    // A third clone gets it from this one as from CI.
    let second = export();
    assert!(second["header"]["gitSaid"].is_null());
    let third = import_results(&store(), &second, options(), None).unwrap();
    assert_eq!((says(), third.results), (Some(true), 1));
    // The size of a linked worktree's `.git` is that of no other, but this pass is
    // not of a run there.
    r.git(&["worktree", "add", "-q", "--detach", "../linked", "HEAD"]);
    let linked = r.root.join("../linked").display().to_string();
    let row =
        "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES('w',?,'',0,1)";
    db.execute(row, [linked]).unwrap();
    assert_eq!(says(), Some(true));
    let own = |run: &str| {
        let set = "UPDATE results SET run_id=?";
        db.execute(set, [run]).unwrap();
    };
    own("run");
    assert_eq!(says(), None);
    db.execute_batch("DELETE FROM worktrees").unwrap();
    assert_eq!(says(), Some(true));
    own("import:imp");
    db.execute_batch("UPDATE imports SET header=json_remove(header,'$.gitSaid')")
        .unwrap();
    assert_eq!(says(), None);
}
