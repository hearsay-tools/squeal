//! D11: proof uses CI's inputs, placement uses the importing worktree's.
mod admission;
mod git_looks;
mod moved;
mod parity;

use super::select::kit::{Repo, header};
use squeal_ci::{
    endpoints::committed_inputs,
    transfer::{ImportOptions, Rekeying, ScratchStore, at_keys_ci, git_entry_hash, import_results},
};
use squeal_json::{Value, array, object, to_string};
use squeal_keys::{
    check_key::{TestFile, encode_segment, key_from_segments},
    environment::config_field_hash,
};
use std::collections::HashMap;

const FILE: &str = "t/a.test.ts";
const FILE_HASH: &str = "c268b68c8004e5e15c47c1b450ece732d462ff5f";
const DIR_HASH: &str = "695e580ff2a64008c6300d67c9942c469259f886";
const METHOD: &str = "static imports plus declared inputs";
fn descriptor(local: bool) -> Value {
    object! {"keyFormat"=>21,"project"=>"unit","runnerName"=>"vitest","runnerVersion"=>"4.1.10",
    "adapterVersion"=>"7","nodeVersion"=>"v24.22.1","platform"=>"linux","arch"=>"x64",
    "installedDependencies"=>"deps","env"=>object!{"names"=>array![],"hash"=>"none"},
    "config"=>object!{"root"=>"r","coverage"=>if local {"on"} else {"off"},"allowOnly"=>config_field_hash(&local.into())},
    "files"=>array![],"ci"=>!local,"browser"=>false}
}
fn store() -> ScratchStore {
    let store = ScratchStore::new().unwrap();
    let db = store.connection();
    db.execute(
        "INSERT INTO environments VALUES('here',?,1)",
        [to_string(&descriptor(true))],
    )
    .unwrap();
    db.execute(
        "INSERT INTO worktree_environment_hashes VALUES('w','unit','here',1)",
        [],
    )
    .unwrap();
    store
}
fn key(env: &str, paths: &[&str], blobs: &HashMap<String, String>, git: Option<&str>) -> String {
    let segments = paths
        .iter()
        .map(|p| {
            encode_segment(
                p,
                if *p == ".git" {
                    git
                } else {
                    blobs.get(*p).map(String::as_str)
                },
            )
        })
        .collect::<Vec<_>>();
    key_from_segments(
        env,
        TestFile {
            project: "unit",
            path: FILE,
        },
        &segments,
        "deps-a",
        "run-a",
    )
}
fn bundle(commit: &str, paths: &[&str], key: &str) -> Value {
    object! {"format"=>"squeal-results/1","header"=>header(commit),
    "environments"=>array![object!{"project"=>"unit","hash"=>"ci","descriptor"=>descriptor(false)}],
    "testFiles"=>array![object!{"project"=>"unit","path"=>FILE,"key"=>key,
        "closure"=>object!{"paths"=>paths.to_vec(),"method"=>METHOD,"complete"=>true},"gitKind"=>true,
        "observed"=>object!{},"keyParts"=>object!{"dependencies"=>"deps-a","runtime"=>"run-a"}}],
    "results"=>array![object!{"project"=>"unit","testPath"=>FILE,"kind"=>"test","fullName"=>"passes",
        "key"=>key,"location"=>Value::Null,"durationMs"=>1.5,"outcome"=>"pass"}],"observedStartup"=>array![]}
}
fn options() -> ImportOptions<'static> {
    ImportOptions {
        import_id: "imp",
        file_hash: "h",
        now: 10,
        dry_run: false,
    }
}
fn held(s: &ScratchStore, k: &str) -> i64 {
    s.connection()
        .query_row("SELECT count(*) FROM results WHERE key=?", [k], |r| {
            r.get(0)
        })
        .unwrap()
}
fn git_case(export: Option<&str>, linked: bool, proven: bool) {
    let r = Repo::new(&[(FILE, "test"), ("src/a.ts", "input")]);
    let root = if linked {
        r.git(&["worktree", "add", "-q", "--detach", "../linked", "HEAD"]);
        r.root.join("../linked").canonicalize().unwrap()
    } else {
        r.root.clone()
    };
    let blobs = committed_inputs(&root, &r.base).unwrap();
    let paths = [".git", "src/a.ts", FILE];
    let local_kind = if linked { FILE_HASH } else { DIR_HASH };
    assert_eq!(git_entry_hash(&root).as_deref(), Some(local_kind));
    let exported = key("ci", &paths, &blobs, export);
    let local = key("here", &paths, &blobs, Some(local_kind));
    let b = bundle(&r.base, &paths, &exported);
    let s = store();
    let here = Rekeying::new("w", &root, Some(&blobs));
    let counts = import_results(&s, &b, options(), Some(&here)).unwrap();
    assert_eq!((counts.results, counts.rekeyed), (1, usize::from(proven)));
    assert_eq!(held(&s, &local), i64::from(proven));
    assert_eq!(held(&s, &exported), i64::from(!proven));
    let why: Option<String> = s
        .connection()
        .query_row("SELECT refused FROM import_rekeys", [], |r| r.get(0))
        .unwrap();
    assert_eq!(why.as_deref(), (!proven).then_some("unproven"));
    let at = at_keys_ci(&root, &blobs, &b["testFiles"][0], "ci", "here");
    assert_eq!(at, proven.then_some(local));
}
#[test]
fn checkout_export_is_current_in_a_linked_worktree() {
    git_case(Some(DIR_HASH), true, true);
}
#[test]
fn linked_export_is_current_in_a_linked_worktree() {
    git_case(Some(FILE_HASH), true, true);
}
#[test]
fn absent_entry_is_current_in_a_checkout() {
    git_case(None, false, true);
}
#[test]
fn arbitrary_git_hash_is_not_proof() {
    git_case(Some(&"0".repeat(40)), true, false);
}

#[test]
fn only_the_git_entry_may_vary() {
    let r = Repo::new(&[(FILE, "test"), ("src/a.ts", "actual")]);
    let mut blobs = committed_inputs(&r.root, &r.base).unwrap();
    let paths = [".git", "src/a.ts", FILE];
    let exported = key("ci", &paths, &blobs, Some(DIR_HASH));
    let b = bundle(&r.base, &paths, &exported);
    blobs.insert("src/a.ts".into(), "bad".into());
    let s = store();
    let here = Rekeying::new("w", &r.root, Some(&blobs));
    let counts = import_results(&s, &b, options(), Some(&here)).unwrap();
    assert_eq!(counts.rekeyed, 0);
    assert_eq!(held(&s, &exported), 1);
}

#[test]
fn adding_git_only_here_uses_the_worktrees_kind_without_changing_proof() {
    let r = Repo::new(&[(FILE, "test")]);
    let blobs = committed_inputs(&r.root, &r.base).unwrap();
    let b = bundle(&r.base, &[FILE], &key("ci", &[FILE], &blobs, None));
    let s = store();
    let db = s.connection();
    db.execute(
        "INSERT INTO meta VALUES('observed.unit',?)",
        [to_string(&object! {FILE=>array![".git"]})],
    )
    .unwrap();
    let here = Rekeying::new("w", &r.root, Some(&blobs));
    let counts = import_results(&s, &b, options(), Some(&here)).unwrap();
    assert_eq!(counts.rekeyed, 1);
    assert_eq!(
        held(&s, &key("here", &[".git", FILE], &blobs, Some(DIR_HASH))),
        1
    );
    assert_eq!(git_entry_hash(&r.root.join("t")), None);
}

#[test]
fn a_dry_run_and_a_wrong_format_never_publish_the_import() {
    use super::select::kit::set;
    let mut b = bundle("c", &[FILE], "exported");
    let s = store();
    let dry = ImportOptions {
        dry_run: true,
        ..options()
    };
    let checked = import_results(&s, &b, dry, None).unwrap();
    assert_eq!(held(&s, "exported"), 0);
    let mut h = b["header"].clone();
    set(&mut h, "keyFormat", 20);
    set(&mut b, "header", h);
    let err = import_results(&s, &b, options(), None).unwrap_err();
    assert_eq!(
        err.to_string(),
        "the export's key format is 20; this Squeal's is 21"
    );
    assert_eq!(held(&s, "exported"), 0);
    assert_eq!(
        checked,
        import_results(&s, &bundle("c", &[FILE], "exported"), options(), None).unwrap()
    );
    assert_eq!(
        (checked.results, checked.closures, checked.rekeyed),
        (1, 1, 0)
    );
}

#[test]
fn distinct_local_lists_keep_the_first_placement_and_stop_at_eight_identities() {
    use squeal_store::repos::TestFileRef;
    let r = Repo::new(&[(FILE, "test")]);
    let mut blobs = committed_inputs(&r.root, &r.base).unwrap();
    let b = bundle(&r.base, &[FILE], &key("ci", &[FILE], &blobs, None));
    let s = store();
    for i in 0..9 {
        let extra = format!("x{i}");
        blobs.insert(extra.clone(), "a".repeat(40));
        let mut here = Rekeying::new("w", &r.root, Some(&blobs));
        let lists = HashMap::from([(TestFileRef::new("unit", FILE), vec![extra])]);
        here.closures = Some(&lists);
        let counts = import_results(&s, &b, options(), Some(&here)).unwrap();
        assert_eq!(
            (counts.results, counts.rekeyed),
            if i < 8 { (1, 1) } else { (0, 0) }
        );
    }
    let db = s.connection();
    let first: String = db
        .query_row(
            "SELECT key FROM import_files WHERE import_id='imp'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(first, key("here", &[FILE, "x0"], &blobs, None));
    assert_eq!(held(&s, &first), 1);
    let why: String = db
        .query_row("SELECT refused FROM import_rekeys", [], |r| r.get(0))
        .unwrap();
    assert_eq!(why, "list");
}

#[test]
fn exports_omit_unavailable_failed_and_absolute_files_and_refuse_absolute_startup() {
    use squeal_ci::transfer::export_results;
    let s = store();
    let b = bundle("c", &[FILE], "k");
    import_results(&s, &b, options(), None).unwrap();
    let db = s.connection();
    db.execute_batch(
        "INSERT INTO main.test_file_keys VALUES
        ('w','unit','pending','p',1,'running'),('w','unit','missing','m',1,NULL),
        ('w','unit','t/a.test.ts','k',1,NULL);
        UPDATE results SET outcome='fail';",
    )
    .unwrap();
    let export = || export_results(&s, "w", &b["header"]);
    assert_eq!(
        export().unwrap().counts,
        object! {"keyed"=>2,"testFiles"=>0,"results"=>0,"noKey"=>1,"noResult"=>1,"failed"=>1,"absolute"=>0}
    );
    db.execute_batch("UPDATE results SET outcome='pass',location_path='C:/private',location_line=1,location_column=1;").unwrap();
    let omitted = export().unwrap();
    assert_eq!(omitted.absolute[0]["path"], "C:/private");
    assert_eq!(omitted.bundle["results"], array![]);
    db.execute_batch(
        r#"UPDATE results SET location_path='relative';
        INSERT INTO meta VALUES('observedStartup.unit','["/absolute"]');"#,
    )
    .unwrap();
    assert_eq!(
        export().err().unwrap().to_string(),
        "squeal export: refuses to write an absolute path: /absolute"
    );
}
