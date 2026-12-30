//! 032-1225: other files are written all the time while oxlint works.
use super::*;

/// Each lint call takes a second.
const TOOL: &str = r#"import { appendFileSync } from "node:fs";
const args = process.argv.slice(2);
const names = args.includes("--") ? args.slice(args.indexOf("--") + 1) : [];
if (args.includes("--print-config")) console.log("{}");
else if (args.includes("--debug")) console.log(names.join("\n"));
else {
  appendFileSync("../starts", names.length + "\n");
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 1000);
  console.log(JSON.stringify({ number_of_files: names.length, diagnostics: [] }));
}
"#;
const FILES: usize = 48;

/// A worktree of which every file has its result.
struct Tree {
    h: squeal_daemon::registration::Handle,
    _pool: squeal_daemon::registration::Owners,
    repo: Repo,
}
impl Tree {
    fn settled() -> Self {
        let repo = Repo::live("import test from 'node:test';test('works',()=>{});", false);
        let root = &repo.root;
        let config = root.join("squeal.config.json");
        let text = fs::read_to_string(&config).unwrap();
        let lint = r#"{"lint":{"enabled":true,"tools":["oxlint"],"include":["src/*.js"]},"#;
        fs::write(&config, text.replacen('{', lint, 1)).unwrap();
        let tool = root.join("node_modules/oxlint");
        fs::create_dir_all(&tool).unwrap();
        fs::write(
            tool.join("package.json"),
            r#"{"version":"1.65.0","bin":"cli.mjs"}"#,
        )
        .unwrap();
        fs::write(tool.join("cli.mjs"), TOOL).unwrap();
        fs::write(root.join("package.json"), "{}").unwrap();
        fs::write(root.join(".oxlintrc.json"), r#"{"rules":{}}"#).unwrap();
        fs::write(root.join("note.txt"), "").unwrap();
        fs::create_dir(root.join("src")).unwrap();
        for i in 0..FILES {
            fs::write(root.join(format!("src/f{i:02}.js")), format!("{i};")).unwrap();
        }
        let (pool, _) = single_slot(&repo);
        let h = pool.start(settings(root)).unwrap();
        h.refresh(false, end()).unwrap();
        let t = Self {
            repo,
            h,
            _pool: pool,
        };
        wait(|| t.passed().len() == FILES);
        t
    }
    fn write(&self, path: &str, text: &str) {
        fs::write(self.repo.root.join(path), text).unwrap();
    }
    /// The key of each file that passed.
    fn passed(&self) -> std::collections::BTreeMap<String, String> {
        writer::snapshot(&self.repo.scratch, StoreKind::Lint, |tx| {
            tx.prepare(
                "SELECT c.path, s.judged_key FROM states s JOIN checks c ON c.id=s.check_id
                 WHERE s.outcome='pass'",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()
        })
        .unwrap()
    }
    /// A chance to write five times a second, until all is done.
    fn write_until(&self, write: impl Fn(usize), done: impl Fn(&Self) -> bool) {
        let starts = self.repo.root.with_file_name("starts");
        fs::write(&starts, "").unwrap();
        let began = std::time::Instant::now();
        let mut n = 0;
        while !done(self) {
            assert!(
                began.elapsed().as_secs() < 45,
                "nothing after {n} writes and the calls {:?}",
                fs::read_to_string(&starts).unwrap()
            );
            n += 1;
            write(n);
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        assert!(!self.h.retire(end()).unwrap().failed);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_backlog_ends_while_another_file_is_written_five_times_a_second() {
    let t = Tree::settled();
    let old = t.passed();
    t.write(".oxlintrc.json", r#"{"rules":{"eqeqeq":"off"}}"#);
    t.write_until(
        |n| t.write("note.txt", &n.to_string()),
        |t| {
            let now = t.passed();
            now.len() == FILES && now.iter().all(|(path, key)| old[path] != *key)
        },
    );
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edited_file_has_its_result_while_one_of_the_same_call_is_written_again() {
    let t = Tree::settled();
    let old = t.passed();
    t.write("src/f00.js", "'at first';");
    t.write("src/f01.js", "'once';");
    // Once in each call, after its start. So it is at rest when the next call
    // begins, and is part of that one too.
    let starts = t.repo.root.with_file_name("starts");
    let seen = std::cell::Cell::new(0);
    t.write_until(
        |n| {
            let calls = fs::read_to_string(&starts).unwrap().lines().count();
            if calls > seen.replace(calls) {
                t.write("src/f00.js", &format!("'again {n}';"));
            }
        },
        |t| (t.passed().get("src/f01.js")).is_some_and(|key| *key != old["src/f01.js"]),
    );
}
