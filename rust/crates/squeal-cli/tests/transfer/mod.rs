mod daemon;

use std::path::Path;
use std::process::Command;

fn run(root: &Path, args: &[&str], code: i32) -> (String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .env_clear()
        .env("HOME", root)
        .env("PATH", std::env::var_os("PATH").unwrap())
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn command_help_precedes_parsing_and_names_only_its_command() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let help = run(dir, &[], 0).0;
    for entry in help
        .lines()
        .filter_map(|line| line.strip_prefix("  squeal "))
    {
        let cmd = entry.split_whitespace().next().unwrap();
        if !cmd.starts_with(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        let (usage, err) = run(dir, &[cmd, "--bad", "--help"], 0);
        assert_eq!(run(dir, &[cmd, "-h"], 0), (usage.clone(), String::new()));
        assert!(err.is_empty() && usage.starts_with("Usage:\n"));
        assert!(usage.contains(&format!("  squeal {entry}\n")), "{usage}");
        if cmd == "setup" {
            let more = include_str!("../../../../../src/cli/setup/command.ts")
                .split_once("const SETUP_USAGE = `")
                .unwrap()
                .1
                .split_once('`')
                .unwrap()
                .0;
            assert!(usage.ends_with(&format!("\n{more}")));
        }
    }
    assert_eq!(
        run(dir, &["reach", "-h"], 0),
        run(dir, &["impact", "--help"], 0)
    );
    assert_eq!(
        run(dir, &["remote", "-h"], 0),
        run(dir, &["pools", "--help"], 0)
    );
    assert_eq!(
        run(dir, &["unknown", "-h"], 2),
        (
            String::new(),
            format!("squeal: unknown command \"unknown\"\n\n{help}")
        )
    );
    assert!(run(dir, &["ps", "--", "--help"], 2).0.is_empty());
}

use squeal_ci::{
    codec::{gzip, read_bundle},
    transfer::ScratchStore,
};
use squeal_json::{Value, array, object, to_string};
use squeal_store::layout::worktree_id_for;
use std::fs;

fn repo() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let git = Command::new("git")
        .env_clear()
        .env("HOME", tmp.path())
        .env("PATH", std::env::var_os("PATH").unwrap())
        .args(["init", "-q"])
        .current_dir(tmp.path())
        .output()
        .unwrap();
    assert!(git.status.success(), "{git:?}");
    tmp
}

fn seeded(dir: &Path) {
    seed_with(dir, |_| {});
}

fn seed_with(dir: &Path, setup: impl FnOnce(&ScratchStore)) {
    let db = ScratchStore::new().unwrap();
    let conn = db.connection();
    let id = worktree_id_for(dir).unwrap();
    conn.execute_batch("INSERT INTO checks VALUES(1,'test','unit','test.ts','works',NULL,NULL,NULL,0,1);
        INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES(1,'k','pass',2.5,'w',1,0,'r',1,1);
        INSERT INTO test_files VALUES('unit','test.ts','[\"test.ts\"]',1,'static imports plus declared inputs',1,'w');
        INSERT INTO meta VALUES('observed.unit','{\"test.ts\":[\"other.ts\"]}'),('observedStartup.unit','[\"start.ts\"]');").unwrap();
    conn.execute("INSERT INTO main.test_file_keys VALUES(?1,'unit','test.ts','k',1,NULL),(?1,'unit','missing.ts',NULL,1,NULL)",[&id]).unwrap();
    conn.execute(
        "INSERT INTO worktree_environment_hashes VALUES(?,'unit','env',1)",
        [&id],
    )
    .unwrap();
    // As the Rust daemon records the set that its run stores.
    let set = squeal_store::result_set::digest("k", [("test", Some("works"), "pass")]);
    let files = format!(r#"[{{"project":"unit","path":"test.ts","sets":["{set}"]}}]"#);
    let run = "INSERT INTO runs VALUES('r','w',1,?,NULL,'',1,1,'completed')";
    conn.execute(run, [files]).unwrap();
    setup(&db);
    fs::create_dir(dir.join(".git/squeal")).unwrap();
    conn.execute(
        "VACUUM INTO ?",
        [dir.join(".git/squeal/store.sqlite").to_str().unwrap()],
    )
    .unwrap();
}

#[test]
fn export_import_dry_run_and_repeated_import_preserve_provenance() {
    let src = repo();
    let dst = repo();
    let root = dst.path();
    let store = root.join(".git/squeal");
    seeded(src.path());
    let file = src
        .path()
        .canonicalize()
        .unwrap()
        .join("squeal-results-unborn.json.gz");
    let path = file.to_str().unwrap();
    assert_eq!(
        run(src.path(), &["export"], 0),
        (
            format!(
                "Exported 1 test file, 1 result, to {path}.\nLeft out: 1 test file with no current key.\n"
            ),
            String::new()
        )
    );
    let bytes = fs::read(&file).unwrap();
    let bundle = read_bundle(&bytes).unwrap();
    assert_eq!(bundle["header"]["source"]["kind"], "local");
    assert_eq!(bundle["results"][0]["fullName"], "works");
    assert_eq!(
        bundle["testFiles"][0]["observed"]["observed"],
        array!["other.ts"]
    );
    let dry = run(root, &["import", "--dry-run", path], 0).0;
    assert!(dry.starts_with("Dry run, nothing written: would import 1 results of 1 test file from local export at an unborn commit."),"{dry}");
    assert!(dry.contains(
        "Added where the store had none: 1 closure lists, 1 observed entries, 1 start-up lists."
    ));
    assert!(dry.contains("Environment of project \"unit\": none recorded for this worktree yet"));
    assert!(!store.exists());
    assert_eq!(
        run(root, &["import", path], 0).0,
        dry.replacen("Dry run, nothing written: would import", "Imported", 1)
    );
    let hash: String = <sha2::Sha256 as sha2::Digest>::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(fs::read(store.join("exports").join(&hash)).unwrap(), bytes);
    let before = fs::read(store.join("store.sqlite")).unwrap();
    assert!(
        run(root, &["import", path, "--dry-run"], 0)
            .0
            .contains("would import 0 results")
    );
    assert_eq!(fs::read(store.join("store.sqlite")).unwrap(), before);
    assert!(
        run(root, &["import", path], 0)
            .0
            .contains("1 the store held at their keys already")
    );
    let opened =
        squeal_store::read_only::open_read_only(&store.join("store.sqlite"), 1000).unwrap();
    let origin: String = opened
        .connection()
        .query_row("SELECT run_id FROM results WHERE key='k'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(origin, format!("import:{}", &hash[..16]));
}

#[test]
fn transfer_usage_and_refusals_do_not_create_a_store() {
    let dir = repo();
    let root = dir.path();
    assert_eq!(
        run(root, &["import"], 2).1,
        "squeal import: names no file\nusage: squeal import <file> [--dry-run]\n"
    );
    assert_eq!(
        run(root, &["export", "--out"], 2).1,
        "squeal export: --out names no file\nusage: squeal export [--out <file>]\n"
    );
    assert!(run(root, &["export"], 1).1.contains("no Squeal store"));
    let path = root.join("bad");
    fs::write(&path, "bad").unwrap();
    assert!(
        run(root, &["import", "bad"], 1)
            .1
            .contains("not a gzipped JSON file")
    );
    for (carry, reason) in [(true, "it is a carry export"), (false, "key format is 0")] {
        let bundle = object! {"format"=>"squeal-results/1","header"=>object!{"commit"=>Value::Null,"squealVersion"=>"v","keyFormat"=>0,"createdAt"=>1,"dirty"=>false,"source"=>object!{"kind"=>"local"},"carry"=>carry},"environments"=>array![],"testFiles"=>array![],"results"=>array![],"observedStartup"=>array![]};
        fs::write(&path, gzip(to_string(&bundle).as_bytes())).unwrap();
        assert!(run(root, &["import", "bad"], 1).1.contains(reason));
    }
    assert!(!root.join(".git/squeal").exists());
}

#[test]
fn absolute_closure_is_omitted_and_never_overwrites_existing_output() {
    let tmp = repo();
    let root = tmp.path();
    seed_with(root, |db| {
        db.connection()
            .execute("UPDATE test_files SET closure_paths='[\"/abs/path\"]'", [])
            .unwrap();
    });
    fs::write(root.join("prior"), "keep").unwrap();
    let (out, err) = run(root, &["export", "--out=prior"], 1);
    assert!(out.is_empty());
    assert_eq!(
        err,
        "squeal export: left out unit:test.ts: it holds the absolute path /abs/path, which an export does not write\nsqueal export: none of the 1 test file with a key has only passes and skips stored at it; 1 test file that holds an absolute path left out; wrote nothing\n"
    );
    assert_eq!(fs::read(root.join("prior")).unwrap(), b"keep");
}

#[test]
fn never_keeps_or_prunes_through_a_link() {
    let tmp = repo();
    let root = tmp.path();
    seeded(root);
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), root.join(".git/squeal/exports")).unwrap();
    run(root, &["export", "--out", "out"], 0);
    run(root, &["import", "out"], 0);
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}
