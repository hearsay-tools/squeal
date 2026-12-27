//! 032-741. After a restart `status` calls this worktree's own pytest results
//! current, and `run --all` runs none of them.
use super::python::{LIB, Scratch, bed};
use super::*;

const LOOKUP: &str = r#","baseline":{"onStart":"lookup-only"}"#;
const RUNS: &str = "SELECT count(*) FROM runs";
const NEWS: &str = "SELECT count(*) FROM transitions";

/// The daemon stops, and the next one starts after `meanwhile`.
fn restart(main: &Repo, child: &mut std::process::Child, meanwhile: impl FnOnce()) {
    main.stop();
    assert!(child.wait().unwrap().success());
    meanwhile();
    *child = main.start();
}

/// `z` fails here until it has the text `good`, and `lib` breaks the other test.
fn kept((main, peer): (Repo, Repo), lib: [&str; 3], z: &str, good: &str) {
    let mut at = Steps::new(&main);
    let mut child = main.start();
    at.done("daemon");
    main.run(&["run", "--all", "--wait"], 1);
    at.done("main run --all");
    let line = (z == "z.test.js").then(|| timeline(&main));
    peer.run(&["run", "--all", "--wait"], 1);
    at.done("peer run --all");
    peer.begin("old");
    peer.after_tools("old");
    at.done("hooks");
    let hooks = Steps::now();
    if let Some(line) = line {
        say(&format!(
            "LINE hooks end {hooks} {}\n",
            line.join().unwrap()
        ));
    }
    main.looked_again();
    at.done("looked again");
    let before = [RUNS, NEWS].map(|sql| main.count(sql));
    let first = main.count(RUNS) as usize;
    for round in 0..2 {
        restart(&main, &mut child, || ());
        at.done(&format!("restart {round}"));
        for (r, name) in [(&main, "main"), (&peer, "peer")] {
            r.run(&["start"], 0);
            at.done(&format!("{name} start"));
            let status = r.run(&["status", "--wait", "20000"], 0);
            let all = "Known failures: 1 (1 test); all 2 test files current";
            at.done(&format!("{name} status"));
            assert!(status.contains(all), "{status}");
            let run = r.run(&["run", "--all", "--wait"], 1);
            at.done(&format!("{name} run --all"));
            assert!(run.contains(z), "{run}");
        }
        at.compare(before, first, z);
        assert_eq!([RUNS, NEWS].map(|sql| main.count(sql)), before);
    }
    // The failure is no news, its fix is, and so is a new failure.
    let text = peer.after_tools("old") + &peer.at_end("old");
    assert!(!text.contains("-> FAIL"), "{text}");
    put(&peer.root, z, good);
    peer.told_once("old", Repo::after_tools, "FAIL -> PASS");
    put(&peer.root, lib[0], lib[1]);
    peer.told_once("old", Repo::after_tools, "PASS -> FAIL");
    main.stop();
    assert!(child.wait().unwrap().success());
}

fn kept_pytest(container: bool) {
    let good = "def test_alone():\n    assert True\n";
    kept(
        bed(container, "assert False", LOOKUP),
        LIB,
        "test_z.py",
        good,
    );
}

#[test]
fn a_restart_keeps_the_results_of_pytest() {
    kept_pytest(false);
}

#[test]
fn a_restart_keeps_the_results_of_pytest_in_a_container() {
    kept_pytest(true);
}

/// As before 032-741.
fn kept_js(runner: &str) {
    let (main, peer) = super::bed(runner);
    let z = "z.test.mjs";
    let good = fs::read_to_string(main.root.join(z)).unwrap();
    for r in [&main, &peer] {
        put(&r.root, z, &good.replace("=>{}", "=>{throw Error('red')}"));
    }
    kept((main, peer), super::LIB, z, &good);
}

#[test]
fn a_restart_keeps_the_results_of_node_test() {
    kept_js("node:test");
}

#[test]
#[ignore = "requires pnpm install"]
fn a_restart_keeps_the_results_of_vitest() {
    kept_js("vitest");
}

#[test]
#[ignore = "requires pnpm install"]
fn a_restart_keeps_the_results_of_jest() {
    let script =
        "import {installJest} from './test/helpers/jest-env.ts';console.log(installJest(30));";
    let main = Repo::new();
    let out = std::process::Command::new("node")
        .args(["--import", "tsx", "--input-type=module", "-e", script])
        .current_dir(crates())
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let jest = String::from_utf8(out.stdout).unwrap();
    let jest = Path::new(jest.trim()).join("node_modules/jest");
    let modules = main.root.join("node_modules");
    fs::create_dir_all(&modules).unwrap();
    symlink(jest.canonicalize().unwrap(), modules.join("jest")).unwrap();
    fs::remove_file(main.root.join("x.test.mjs")).unwrap();
    let lib = ["lib.js", "exports.good=false;", "exports.good=true;"];
    for (name, text) in [
        (
            "squeal.config.json",
            r#"{"jest":[{"name":"app","config":"jest.config.js"}],"coverage":{"enabled":false},"complexity":{"enabled":false}}"#,
        ),
        (
            "jest.config.js",
            "module.exports={testEnvironment:'node',testMatch:['<rootDir>/*.test.js']};",
        ),
        ("package.json", r#"{"name":"app","private":true}"#),
        (".gitignore", "node_modules\n"),
        (lib[0], lib[2]),
        (
            "x.test.js",
            "test('uses',()=>{if(!require('./lib.js').good)throw Error('red')});",
        ),
        ("z.test.js", "test('alone',()=>{throw Error('red')});"),
    ] {
        put(&main.root, name, text);
    }
    main.git(&["add", "-A"]);
    main.git(&["commit", "-qm", "tests"]);
    let peer = main.peer();
    kept((main, peer), lib, "z.test.js", "test('alone',()=>{});");
}

/// What changed while the daemon was down runs, here and with its own answer.
#[test]
fn a_change_before_the_restart_runs_what_it_moved() {
    let (main, _peer) = bed(false, "assert True", LOOKUP);
    let t = Scratch(main.home.clone());
    let mut child = main.start();
    main.run(&["run", "--all", "--wait"], 0);
    let files =
        "SELECT count(*) FROM results r JOIN checks c ON c.id=r.check_id WHERE c.kind='file'";
    let conftest = "import pytest\n@pytest.fixture(autouse=True)\ndef broken(): assert False\n";
    let site = t.site();
    let cases: [(&str, PathBuf, &str, i64, i32); 5] = [
        ("source", main.root.join(LIB[0]), LIB[1], 1, 1),
        ("source back", main.root.join(LIB[0]), LIB[2], 0, 0),
        ("package", site.join("extra.py"), "", 2, 0),
        (".pth", site.join("extra.pth"), "# other\n", 2, 0),
        ("conftest", main.root.join("conftest.py"), conftest, 2, 1),
    ];
    for (name, path, text, moved, code) in cases {
        let before = main.count(files);
        restart(&main, &mut child, || fs::write(path, text).unwrap());
        main.run(&["run", "--all", "--wait"], code);
        assert_eq!(main.count(files) - before, moved, "{name}");
    }
    main.stop();
    assert!(child.wait().unwrap().success());
}

/// Probe: which command added which run.
struct Steps<'a> {
    main: &'a Repo,
    lines: Vec<String>,
}

impl<'a> Steps<'a> {
    fn new(main: &'a Repo) -> Self {
        Self {
            main,
            lines: vec![],
        }
    }

    fn now() -> u128 {
        let now = std::time::SystemTime::now();
        now.duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    }

    fn done(&mut self, what: &str) {
        let runs = self.rows("SELECT count(*),sum(ended_at IS NULL) FROM runs");
        let marks = "SELECT key,value FROM meta WHERE key LIKE 'reruns:%'";
        let marks = self.rows(marks);
        self.lines.push(format!(
            "{} {what}: runs {runs:?} marks {marks:?}",
            Self::now()
        ));
    }

    fn rows(&self, sql: &str) -> Vec<String> {
        let db = self.main.store();
        let mut q = match db.prepare(sql) {
            Ok(q) => q,
            Err(e) => return vec![e.to_string()],
        };
        let n = q.column_count();
        let row = |r: &rusqlite::Row<'_>| {
            let one = |i| {
                r.get::<_, rusqlite::types::Value>(i)
                    .map(|v| format!("{v:?}"))
            };
            Ok((0..n)
                .map(one)
                .collect::<rusqlite::Result<Vec<_>>>()?
                .join(" | "))
        };
        q.query_map([], row)
            .and_then(|rows| rows.collect())
            .unwrap_or_else(|e| vec![e.to_string()])
    }

    fn compare(&self, before: [i64; 2], first: usize, z: &str) {
        let now = [RUNS, NEWS].map(|sql| self.main.count(sql));
        let Some(path) = std::env::var_os("RESTART_LOG") else {
            return;
        };
        let mut out = format!(
            "{} {z} before {before:?} now {now:?}\n",
            if now == before { "SAME" } else { "MORE" }
        );
        if now != before {
            for sql in [
                "SELECT started_at,ended_at,end_state,worktree_id,revision,test_files,checkpoint_id,id,log_dir FROM runs ORDER BY started_at,rowid",
                "SELECT * FROM test_file_keys",
                "SELECT * FROM transitions",
                "SELECT r.*,c.project,c.test_path,c.full_name FROM results r JOIN checks c ON c.id=r.check_id",
                "SELECT key,substr(value,1,1500) FROM meta",
            ] {
                out += &format!("--- {sql}\n{}\n", self.rows(sql).join("\n"));
            }
            out += &format!("--- steps\n{}\n", self.lines.join("\n"));
            let dirs = "SELECT log_dir FROM runs ORDER BY started_at,rowid";
            let db = self.main.store();
            let mut q = db.prepare(dirs).unwrap();
            let dirs: Vec<String> = q
                .query_map([], |r| r.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            for dir in dirs.into_iter().skip(first) {
                files(Path::new(&dir), &mut out);
            }
            files(&self.main.root.join(".git/squeal/logs"), &mut out);
        }
        let mut log = fs::OpenOptions::new();
        let mut log = log.create(true).append(true).open(path).unwrap();
        std::io::Write::write_all(&mut log, out.as_bytes()).unwrap();
    }
}

fn files(dir: &Path, out: &mut String) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, out);
        } else {
            let text = fs::read(&path).unwrap_or_default();
            let text = String::from_utf8_lossy(&text[..text.len().min(30_000)]).into_owned();
            *out += &format!("--- file {}\n{text}\n", path.display());
        }
    }
}

fn say(text: &str) {
    let Some(path) = std::env::var_os("RESTART_LOG") else {
        return;
    };
    let mut log = fs::OpenOptions::new();
    let mut log = log.create(true).append(true).open(path).unwrap();
    std::io::Write::write_all(&mut log, text.as_bytes()).unwrap();
}

/// Each change of what `looked_again` reads, until the five runs of Jest have
/// ended. `open` is its own sum, `null` the withdrawn keys that it leaves out.
fn timeline(main: &Repo) -> std::thread::JoinHandle<String> {
    let db = main.store();
    std::thread::spawn(move || {
        let sql = "SELECT 'open '||(SELECT count(pending)+count(DISTINCT path||key)-count(DISTINCT path)
              +(SELECT count(*) FROM meta WHERE key LIKE 'reruns:%' AND value LIKE '%\"pending\":true%')
              FROM test_file_keys)
            ||' own '||(SELECT count(*) FROM test_file_keys k WHERE NOT EXISTS (SELECT 1 FROM meta m
              WHERE m.key='dev.results.'||json_array(k.worktree_id,k.project,k.path)
              AND instr(m.value,'\"key\":\"'||k.key||'\"')
              AND (NOT instr(m.value,'\"producer\":') OR NOT EXISTS (SELECT 1 FROM results r
                JOIN checks c ON c.id=r.check_id WHERE r.key=k.key AND r.outcome='fail'
                AND c.project=k.project AND c.test_path=k.path))))
            ||' null '||(SELECT count(*)-count(key) FROM test_file_keys)
            ||' started '||(SELECT count(*) FROM runs)
            ||' ended '||(SELECT count(ended_at) FROM runs)
            ||' z '||coalesce((SELECT group_concat(substr(worktree_id,1,3)||'='||coalesce(substr(key,1,4),'-')
                ||coalesce('/'||pending,''),',') FROM test_file_keys WHERE path='z.test.js'),'')";
        let end = Instant::now() + Duration::from_secs(20);
        let mut last = String::new();
        let mut out = String::new();
        loop {
            let now: String = db
                .query_row(sql, [], |r| r.get(0))
                .unwrap_or_else(|e| e.to_string());
            if now != last {
                out += &format!("; {} {now}", Steps::now());
                last = now;
            }
            if last.starts_with("open 0 own 0 null 0 started 5 ended 5") {
                return format!("DONE {out}");
            }
            if Instant::now() > end {
                return format!("STUCK {out}");
            }
            std::thread::sleep(Duration::from_millis(3));
        }
    })
}
