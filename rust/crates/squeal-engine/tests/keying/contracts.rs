use super::*;
use squeal_engine::revision::{Batch, Candidate, FileStat, Source, Trigger};
use squeal_keys::packages::{PackageImport, RunnerPackages};
use std::io;

// The validity corpus supplies synthetic file ids, not git blobs. Feed just
// those ids through the actual ledger after registration. Installs use disk.
struct Golden<'a>(&'a Value);
impl Source for Golden<'_> {
    fn stat(&mut self, path: &[u8]) -> io::Result<Option<FileStat>> {
        Ok(self.hash(path)?.map(|_| FileStat {
            mtime_ms: 1.,
            ctime_ms: 1.,
            size: 1,
            inode: 1,
        }))
    }
    fn hash(&mut self, path: &[u8]) -> io::Result<Option<String>> {
        Ok(self.0[str::from_utf8(path).unwrap()]
            .as_str()
            .map(String::from))
    }
    fn now(&mut self) -> i64 {
        10000
    }
}
fn imports(p: &Value, field: &str) -> Vec<PackageImport> {
    p[field]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| PackageImport {
            from: r["from"].as_str().unwrap().into(),
            name: r["name"].as_js_str().unwrap().clone(),
            manifest: r["manifest"].as_bool() == Some(true),
        })
        .collect()
}
fn packages(p: &Value) -> RunnerPackages {
    RunnerPackages {
        imports: imports(p, "imports"),
        runner: imports(p, "runner"),
        builtins: p["builtins"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().into())
            .collect(),
    }
}
#[test]
fn disk_installs_match_the_typescript_corpus_through_both_engine_keys() {
    let mut matched = 0;
    for line in include_str!("../../../../../test/contracts/keys/vectors.jsonl").lines() {
        let v = squeal_json::parse(line).unwrap();
        let input = &v["input"];
        if v["kind"].as_str() != Some("corpusKey") || input.get("installed").is_none() {
            continue;
        }
        let mut t = Fixture::new();
        t.write(".gitignore", "node_modules/\n");
        for (path, bytes) in input["installed"].as_object().unwrap().iter() {
            t.write(path.as_str().unwrap(), bytes.as_str().unwrap());
        }
        t.policy.insert(
            "env",
            object! {"allowlist"=>array!["NODE_ENV","CI","UNSET","CI"]},
        );
        t.environments[0].runner.files = vec!["vitest.config.ts".into(), "test/setup.ts".into()];
        t.add(
            "test/a.test.ts",
            &["src/missing.ts", "src/b.ts", "src/a.ts", "src/b.ts"],
        );
        if let Some(p) = input.get("packages") {
            t.environments[0].packages = Some(packages(&p["environment"]));
            t.closures[0].packages = Some(packages(&p["testFile"]));
        }
        t.pass();
        assert!(t.refresh().unwrap().is_none());
        t.pass();
        let hashes = &input["hashes"];
        let candidates = hashes
            .as_object()
            .unwrap()
            .iter()
            .map(|(p, _)| Candidate::file(t.id(p.as_str().unwrap())))
            .collect();
        let batch = Batch {
            head: t.ledger.head().unwrap().clone(),
            trigger: Trigger::Watch,
            created_at: 10,
            candidates,
        };
        let stage = t.ledger.stage(&mut Golden(hashes), batch).unwrap();
        t.ledger.accept(stage).unwrap();
        let i = t.refresh().unwrap().unwrap();
        let project = &i.projects["app"];
        let expected = &v["output"];
        let name = &v["name"];
        assert_eq!(
            project.installed,
            expected["installed"]["fingerprint"].as_str().unwrap(),
            "{name}"
        );
        assert_eq!(
            project.note.as_ref(),
            expected["installed"]["note"].as_js_str(),
            "{name}"
        );
        assert_eq!(
            project.patches,
            expected["installed"]["patches"].as_str().unwrap(),
            "{name}"
        );
        assert_eq!(
            project.environment.hash,
            expected["keys"]["env"].as_str().unwrap(),
            "{name}"
        );
        let f = i.get(&t.ledger, &file("test/a.test.ts")).unwrap();
        assert_eq!(
            f.dependencies,
            expected["dependencies"].as_str().unwrap(),
            "{name}"
        );
        assert_eq!(f.key, expected["keys"]["check"].as_str().unwrap(), "{name}");
        matched += 1;
    }
    assert_eq!(matched, 14);
}

fn npm() -> Fixture {
    let mut t = Fixture::new();
    t.write(".gitignore", "node_modules/\n");
    t.write("node_modules/p/index.js", "export default 1");
    t.write(
        "node_modules/.package-lock.json",
        r#"{"packages":{"node_modules/p":{"version":"1"}}}"#,
    );
    t.add("a", &[]);
    t.add("b", &[]);
    t.environments[0].packages = Some(RunnerPackages::default());
    t.closures[0].packages = Some(RunnerPackages::default());
    t.pass();
    t
}
#[test]
fn npm_unknown_is_whole_empty_is_scoped_and_completion_rereads_disk() {
    let mut t = npm();
    let i = t.index();
    assert!(
        i.get(&t.ledger, &file("b"))
            .unwrap()
            .dependencies
            .starts_with("whole:")
    );
    t.write(
        "node_modules/.package-lock.json",
        r#"{"packages":{"node_modules/p":{"version":"2"}}}"#,
    );
    t.pass();
    let j = t.index();
    assert_eq!(t.key(&i, "a"), t.key(&j, "a"));
    assert_ne!(t.key(&i, "b"), t.key(&j, "b"));
    t.closures[0]
        .packages
        .as_mut()
        .unwrap()
        .builtins
        .push("child_process".into());
    let k = t.index();
    assert_eq!(
        k.get(&t.ledger, &file("a")).unwrap().dependencies,
        k.get(&t.ledger, &file("b")).unwrap().dependencies
    );
}
#[cfg(target_os = "linux")] // APFS rejects non-UTF-8 names.
#[test]
fn a_late_disk_error_in_of_rejects_the_whole_attempt() {
    use std::{ffi::OsStr, fs, os::unix::ffi::OsStrExt};
    let mut t = npm();
    let bad = t
        .env
        .root()
        .join("node_modules/p")
        .join(OsStr::from_bytes(b"bad-\xff"));
    fs::write(&bad, []).unwrap();
    t.write(
        "node_modules/.package-lock.json",
        r#"{"packages":{"node_modules/p":{"version":"1"}}}"#,
    );
    t.pass();
    // No file scans p yet. Its name is not a git member either.
    let clean = t.index();
    assert!(clean.projects["app"].note.is_none());
    t.closures[1].packages = Some(RunnerPackages {
        imports: vec![PackageImport {
            from: "".into(),
            name: "p".into(),
            manifest: false,
        }],
        ..Default::default()
    });
    let error = t.refresh().err().expect("published the opaque fallback");
    assert!(error.to_string().contains("node_modules/p"), "{error}");
    fs::remove_file(bad).unwrap();
    t.pass();
    t.index();
}
