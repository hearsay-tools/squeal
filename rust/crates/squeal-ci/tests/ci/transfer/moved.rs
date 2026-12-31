//! 032-1261: a list that moved elsewhere takes no file again whose own names stand.
use super::*;
use squeal_ci::transfer::moved;
use squeal_keys::digest::sha256_text;
use squeal_store::repos::TestFileRef;

#[test]
fn only_a_file_with_other_imports_or_other_observed_names_is_taken_again() {
    let r = Repo::new(&[(FILE, "test"), ("src/a.ts", "input"), ("run.json", "{}")]);
    let blobs = committed_inputs(&r.root, &r.base).unwrap();
    let paths = ["src/a.ts", FILE];
    let s = store();
    let db = s.connection();
    let observed = |names: &str| {
        let sql = "INSERT OR REPLACE INTO meta VALUES('observed.unit',?)";
        db.execute(sql, [names]).unwrap();
    };
    // Its run reads a file that no import names.
    let names = format!(r#"{{"{FILE}":["run.json"],"t/other.test.ts":["o.json"]}}"#);
    observed(&names);
    let file = TestFileRef::new("unit", FILE);
    let list = |paths: &[&str]| paths.iter().map(|p| p.to_string()).collect::<Vec<_>>();
    let own = HashMap::from([(file.clone(), list(&paths))]);
    let mut here = Rekeying::new("w", &r.root, Some(&blobs));
    here.closures = Some(&own);
    let b = bundle(&r.base, &paths, &key("ci", &paths, &blobs, None));
    let counts = import_results(&s, &b, options(), Some(&here)).unwrap();
    assert_eq!((counts.results, counts.rekeyed), (1, 1));

    let sql = "SELECT list FROM import_rekeys";
    let stored: String = db.query_row(sql, [], |r| r.get(0)).unwrap();
    // What was compared before: the imports alone never match.
    let bare = sha256_text(&to_string(&list(&paths).into()));
    assert_ne!(stored, bare[..32]);
    let due = |own: Option<&[&str]>| {
        let compared = HashMap::from([(file.clone(), stored.clone())]);
        let due = moved(db, compared, |_| own.map(list)).unwrap();
        due.contains(&file)
    };
    assert!(!due(Some(&paths)), "nothing of it moved");
    assert!(!due(None), "no list here yet");
    assert!(due(Some(&["src/a.ts", "src/b.ts", FILE])), "a new import");
    assert!(due(Some(&[FILE])), "an import less");
    observed(&names.replace(r#""run.json""#, r#""run.json","more.json""#));
    assert!(due(Some(&paths)), "its run observed another name");
    observed(&names.replace("run.json", "else.json"));
    assert!(due(Some(&paths)), "its run observed another name instead");
    observed(&names.replace("o.json", "p.json"));
    assert!(!due(Some(&paths)), "only another file's names moved");
    db.execute("DELETE FROM meta", []).unwrap();
    assert!(due(Some(&paths)), "no observed names any more");
}
