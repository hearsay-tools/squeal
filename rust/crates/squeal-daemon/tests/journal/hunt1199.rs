//! Review probe of 032-1199 part c: random moves of ignored output folders.
//! Directly after each withdrawal and at each later save, the keys that the
//! store still has are those of a cold engine on a copy of the disk, and what
//! it calls current is what a plain run says.
use super::fixture::*;
use crate::random::Random;
use squeal_daemon::journal::{Journal, Progress};
use squeal_engine::assembly::Write;
use squeal_scheduler::Phase;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const FILLERS: usize = 26;
const L: &str = ".build/listed";

type Map<T> = BTreeMap<String, T>;

fn var(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.into())
}
fn epoch() -> i64 {
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    d.as_millis() as i64
}

fn tests(world: &str) -> Vec<(String, String)> {
    let vitest = world.starts_with("vitest");
    let head = if vitest {
        "import {test,expect} from 'vitest';"
    } else {
        "import test from 'node:test';"
    };
    let common = "import fs from 'node:fs';import {execFileSync} from 'node:child_process';import {createRequire} from 'node:module';
const even=n=>{if(typeof n!=='number'||n%2)throw Error('odd '+n)};";
    let mut all = vec![];
    let mut add = |name: &str, imports: &str, body: &str| {
        all.push((
            format!("{name}.test.mjs"),
            format!("{head}{imports}{common}\ntest('t',async()=>{{{body}}});\n"),
        ))
    };
    for i in 0..FILLERS {
        add(
            &format!("f{i}"),
            &format!("import v from './v{i}.mjs';"),
            "even(v);",
        );
    }
    add("list1", "", "even(fs.readdirSync('.build/listed').length);");
    add(
        "list2",
        "import ls from './lib/ls.mjs';",
        "even(ls().join('').length);",
    );
    add(
        "listp",
        "",
        "even((await fs.promises.readdir('.build/listed')).length);",
    );
    add(
        "rec",
        "",
        "even(fs.readdirSync('.build',{recursive:true}).length);",
    );
    add("other", "", "even(fs.readdirSync('.build/other').length);");
    add(
        "sub",
        "",
        "even(Number(execFileSync(process.execPath,['-e',\"process.stdout.write(''+require('fs').readdirSync('.build/listed').length)\"])+''));",
    );
    add("rf", "", "even(fs.readFileSync('.build/out.txt','utf8').length);");
    add(
        "rfl",
        "",
        "even(fs.readFileSync('.build/listed/data.txt','utf8').length);",
    );
    add("ex", "", "even(fs.existsSync('.build/listed/flag')?1:0);");
    add(
        "st",
        "",
        "even(fs.statSync('.build/listed/e1',{throwIfNoEntry:false})?.isDirectory()?1:0);",
    );
    add(
        "req",
        "",
        "even(createRequire(import.meta.url)('./.build/listed/ext'));",
    );
    add(
        "imp",
        "import v from './.build/listed/mod.mjs';",
        "even(v);",
    );
    add("pk", "import v from './.build/listed/pk.mjs';", "even(v);");
    if vitest {
        add("dir", "import v from './.build/listed/dx';", "even(v);");
        add(
            "mock",
            "import {vi} from 'vitest';import v from './.build/listed/mk.mjs';vi.mock('./.build/listed/mk.mjs');",
            "even(v);",
        );
        add("cfg", "", "even(Number(process.env.N??globalThis.N??0));");
        add("vext", "import v from './.build/listed/vx';", "even(v);");
        add(
            "snap",
            "",
            "await expect('s').toMatchFileSnapshot('./.build/listed/s.snap');",
        );
    }
    match world {
        "vitest-glob" => add(
            "glob",
            "",
            "even(Object.keys(import.meta.glob('./.build/listed/*.js')).length);",
        ),
        _ => (),
    }
    all
}

/// What is in a listed folder at first.
fn furnish(dir: &Path) {
    let _ = fs::create_dir_all(dir);
    for (name, text) in [
        ("mod.mjs", "export default 2;"),
        ("pk.mjs", "import d from 'dep';export default d;"),
        ("ext.json", "2"),
        ("vx.js", "export default 2;"),
        ("data.txt", "ab"),
        ("s.snap", "s"),
        ("mk.mjs", "export default 2;"),
        ("dx/index.js", "export default 2;"),
    ] {
        let _ = fs::create_dir_all(dir.join(name).parent().unwrap());
        let _ = fs::write(dir.join(name), text);
    }
}

fn ignored(root: &Path) {
    fs::create_dir_all(root.join(".build/other")).unwrap();
    furnish(&root.join(L));
    fs::write(root.join(".build/out.txt"), "ab").unwrap();
    fs::create_dir_all(root.join("node_modules/dep")).unwrap();
    fs::write(
        root.join("node_modules/dep/package.json"),
        r#"{"name":"dep","version":"1.0.0","type":"module","main":"index.js"}"#,
    )
    .unwrap();
    fs::write(root.join("node_modules/dep/index.js"), "export default 2;").unwrap();
    let vitest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../node_modules/vitest")
        .canonicalize();
    if let Ok(vitest) = vitest {
        let _ = symlink(vitest, root.join("node_modules/vitest"));
    }
}

fn repo(world: &str) -> Repo {
    Repo::init(|root| {
        let put = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
        let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let inputs = if world.ends_with("declared") {
            r#""inputs":[".build/listed/*.js"],"#
        } else {
            ""
        };
        let runner = if world.starts_with("vitest") {
            String::new()
        } else {
            format!(
                r#""nodeTest":[{{"name":"app","node":"{node}","include":["*.test.mjs"]}}],"#
            )
        };
        let python = if world == "node-pytest" {
            fs::create_dir(root.join("py")).unwrap();
            put(
                "py/test_list.py",
                "import os\ndef test_t():\n    assert len(os.listdir('.build/listed')) % 2 == 0\n",
            );
            for i in 0..12 {
                put(&format!("py/test_f{i}.py"), "def test_t():\n    pass\n");
            }
            let py = std::env::var("HUNT_PYTHON").unwrap();
            format!(r#""pytest":[{{"name":"py","include":["py/test_*.py"],"python":"{py}"}}],"#)
        } else {
            String::new()
        };
        put(
            "squeal.config.json",
            &format!(
                r#"{{{inputs}{runner}{python}"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
            ),
        );
        put("package.json", r#"{"type":"module"}"#);
        put(
            ".gitignore",
            "node_modules/\n.build/\n__pycache__/\n.pytest_cache/\n",
        );
        if world.starts_with("vitest") {
            let read = "import fs from 'node:fs';const n=fs.readdirSync('.build/listed').length;";
            let (first, setup) = match world {
                "vitest-config" => (format!("{read}process.env.N=''+n;"), ""),
                "vitest-setup" => {
                    put("setup.mjs", &format!("{read}globalThis.N=n;"));
                    (String::new(), "setupFiles:['./setup.mjs'],")
                }
                _ => (String::new(), ""),
            };
            put(
                "vitest.config.mjs",
                &format!(
                    "{first}export default {{test:{{{setup}cache:false,include:['*.test.mjs','.build/listed/*.test.mjs']}}}};"
                ),
            );
        }
        fs::create_dir(root.join("lib")).unwrap();
        put(
            "lib/ls.mjs",
            "import fs from 'node:fs';export default ()=>fs.readdirSync('.build/listed');",
        );
        for i in 0..FILLERS {
            put(&format!("v{i}.mjs"), "export default 2;");
        }
        for (name, text) in tests(world) {
            put(&name, &text);
        }
        ignored(root);
    })
}

/// What a plain run says of each test file.
fn plain(root: &Path, world: &str) -> Map<bool> {
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let mut out = Map::new();
    if world.starts_with("vitest") {
        let tmp = tempfile::tempdir().unwrap();
        let to = tmp.path().join("out.json");
        let run = Command::new(std::env::var("SQUEAL_NODE").unwrap())
            .current_dir(root)
            .env("CI", "1")
            .args(["node_modules/vitest/vitest.mjs", "run", "--reporter=json"])
            .arg(format!("--outputFile={}", to.display()))
            .output()
            .unwrap();
        let text = fs::read_to_string(&to)
            .unwrap_or_else(|e| panic!("{e} {}", String::from_utf8_lossy(&run.stderr)));
        let json = squeal_json::parse(&text).unwrap();
        for file in json["testResults"].as_array().unwrap() {
            let name = file["name"].as_str().unwrap();
            let name = Path::new(name).strip_prefix(root).unwrap();
            out.insert(
                name.to_str().unwrap().into(),
                file["status"].as_str() == Some("passed"),
            );
        }
        return out;
    }
    let names: Vec<_> = tests(world).into_iter().map(|(n, _)| n).collect();
    for some in names.chunks(4) {
        thread::scope(|s| {
            let runs: Vec<_> = some
                .iter()
                .map(|n| {
                    let node = &node;
                    let run = move || {
                        let mut run = Command::new(node);
                        run.current_dir(root).env_remove("NODE_TEST_CONTEXT");
                        run.arg(n).output().unwrap().status.success()
                    };
                    (n, s.spawn(run))
                })
                .collect();
            for (n, run) in runs {
                out.insert(n.clone(), run.join().unwrap());
            }
        });
    }
    if world == "node-pytest" {
        let len = fs::read_dir(root.join(L)).map(|d| d.count());
        out.insert("py/test_list.py".into(), len.is_ok_and(|n| n % 2 == 0));
        for i in 0..12 {
            out.insert(format!("py/test_f{i}.py"), true);
        }
    }
    out
}

struct Tree {
    root: PathBuf,
    j: Journal,
    lives: usize,
    truth: Map<bool>,
}

struct Hunt {
    world: String,
    repo: Repo,
    trees: Vec<Tree>,
    start: Instant,
    skew: u64,
    colds: usize,
    faults: Vec<String>,
    /// A wrong verdict under a key that a cold engine makes too: not seen by
    /// any engine, before or after the change.
    blind: BTreeMap<String, usize>,
    counts: BTreeMap<String, usize>,
}

impl Hunt {
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64 + self.skew + 1
    }
    fn count(&mut self, what: impl Into<String>, n: usize) {
        *self.counts.entry(what.into()).or_default() += n;
    }

    /// File to key, for what is current in the store, and its verdict.
    fn stored(&self, at: usize) -> (Map<String>, Map<bool>) {
        let id = self.trees[at].j.engine().worktree().to_owned();
        self.repo.read(|tx| {
            let keys = tx
                .prepare("SELECT path,key FROM test_file_keys WHERE worktree_id=? AND key IS NOT NULL")?
                .query_map([&id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let says = tx
                .prepare(
                    "SELECT c.test_path,min(s.outcome='pass') FROM known_states s
                    JOIN checks c ON c.id=s.check_id
                    WHERE s.worktree_id=? AND s.validity='current' GROUP BY c.test_path",
                )?
                .query_map([&id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            Ok((keys, says))
        })
    }

    /// The keys of a new engine with an empty store on a copy of this disk,
    /// which knows what the runs here read.
    fn cold(&mut self, at: usize) -> Result<Map<String>, String> {
        let root = self.trees[at].root.clone();
        let rows: Vec<(String, String)> = self.repo.read(|tx| {
            tx.prepare(
                "SELECT key,CAST(value AS TEXT) FROM meta WHERE key LIKE 'observed%' OR key LIKE 'globListings%' OR key LIKE 'dev.inventory.recursive.%'",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
        });
        let copy = Repo::init(|to| {
            fs::remove_file(to.join("tracked")).unwrap();
            for entry in fs::read_dir(&root).unwrap() {
                let entry = entry.unwrap().path();
                if entry.file_name().unwrap() != ".git" {
                    // An unreadable folder arrives empty and unreadable.
                    Command::new("cp").arg("-a").arg(&entry).arg(to).output().unwrap();
                }
            }
        });
        for (key, value) in rows {
            copy.fault_db()
                .execute("INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)", [key, value])
                .unwrap();
        }
        self.colds += 1;
        let mut j = copy.start("cold");
        j.engine_mut().hold_until(Some(u64::MAX));
        let start = Instant::now();
        let keys = loop {
            if start.elapsed() > Duration::from_secs(20) {
                break Err(format!("cold: {:?}", j.engine().control().problem));
            }
            if j.engine().pending().is_none() {
                j.sync_shared().unwrap();
            }
            let now = start.elapsed().as_millis() as u64 + 1;
            j.engine_mut().step(now, epoch()).unwrap();
            if j.engine().control().ready && j.engine().pending().is_none() {
                let files = j.engine().status().files;
                break Ok(files.into_iter().map(|f| (f.file.path, f.key)).collect());
            }
            j.poll(epoch()).unwrap();
            thread::sleep(Duration::from_millis(2));
        };
        let _ = j.retire();
        // Or the copy cannot be removed.
        let _ = fs::set_permissions(copy.root.join(L), fs::Permissions::from_mode(0o755));
        let _ = copy.close();
        keys
    }

    /// What is current now is current for a cold engine, and true.
    fn check(&mut self, at: usize, cold: &Result<Map<String>, String>, when: &str) {
        let (keys, says) = self.stored(at);
        for (file, verdict) in &says {
            let Some(key) = keys.get(file) else {
                let text = format!("CURRENT WITHOUT KEY {file} {when}");
                self.faults.push(text);
                continue;
            };
            let wrong = self.trees[at].truth.get(file) != Some(verdict);
            let same = match cold {
                Ok(cold) => cold.get(file) == Some(key),
                Err(_) => false,
            };
            if !same {
                let truth = self.trees[at].truth.get(file);
                let text = format!(
                    "{} {file} says pass={verdict}, plain {truth:?}, {when}{}",
                    if wrong { "WRONG RESULT" } else { "OLD KEY" },
                    cold.as_ref().err().map_or("", |e| e)
                );
                eprintln!("FAULT {text}");
                self.faults.push(text);
            } else if wrong {
                *self.blind.entry(file.clone()).or_default() += 1;
            }
        }
        self.count("results checked", says.len());
    }

    /// One turn of the engine. True when it saved a pass over the disk.
    fn turn(&mut self, at: usize) -> bool {
        let now = self.now();
        let j = &mut self.trees[at].j;
        if j.engine().pending().is_none() {
            j.sync_shared().unwrap();
            j.engine_mut().step(now, epoch()).unwrap();
        }
        let pass = matches!(j.engine().pending(), Some((_, Write::Revision(_))));
        if j.engine().pending().is_some() {
            let start = Instant::now();
            loop {
                assert!(start.elapsed() < Duration::from_secs(20));
                match j.poll(epoch()).unwrap() {
                    Progress::Committed(_) => return pass,
                    Progress::Idle => return false,
                    Progress::Pending => thread::sleep(Duration::from_millis(1)),
                }
            }
        }
        thread::sleep(Duration::from_millis(1));
        false
    }

    /// Until nothing is due. Compares with the store after each save.
    fn settle(&mut self, at: usize, cold: &Result<Map<String>, String>, when: &str) -> bool {
        let mut start = Instant::now();
        let mut jumps = 0;
        let mut last = None;
        while start.elapsed() < Duration::from_secs(12) {
            self.turn(at);
            let stats = self.repo.writer.stats().committed_changes;
            if last != Some(stats) {
                last = Some(stats);
                self.check(at, cold, when);
            }
            let e = self.trees[at].j.engine();
            if e.pending().is_some() || !e.control().ready || e.control().running {
                continue;
            }
            let files = e.status().files;
            if files.iter().all(|f| f.current) {
                return true;
            }
            let rests = |f: &squeal_engine::assembly::FileStatus| {
                f.current || f.phase == Some(Phase::Unknown)
            };
            if files.iter().all(rests) {
                if jumps == 3 {
                    return false;
                }
                jumps += 1;
                self.skew += 1_000_000;
                start = Instant::now();
            }
        }
        false
    }

    #[allow(unsafe_code)]
    fn restart(&mut self, at: usize, killed: bool) {
        let tree = &mut self.trees[at];
        tree.lives += 1;
        let next = format!("life{at}-{}", tree.lives);
        let id = tree.j.engine().worktree().to_owned();
        // A journal cannot leave the field empty, so a new one starts after it.
        unsafe {
            let old = std::ptr::read(&tree.j);
            if killed {
                drop(old);
                squeal_daemon::journal::fence(&self.repo.writer, &id).unwrap();
            } else {
                old.retire().unwrap();
            }
            let new = self.repo.at(&tree.root, &next);
            std::ptr::write(&mut tree.j, new);
        }
    }
}

/// One change of the disk. What it did.
fn act(r: &mut Random, root: &Path, n: usize) -> String {
    let dir = root.join(L);
    let odd = fs::symlink_metadata(&dir).map_or(true, |m| !m.is_dir())
        || fs::read_dir(&dir).is_err()
        || dir.join(".git").exists();
    if odd && r.below(10) < 7 {
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o755));
        if fs::symlink_metadata(&dir).is_ok_and(|m| m.is_symlink()) {
            let _ = fs::remove_file(&dir);
        }
        let _ = fs::remove_dir_all(dir.join(".git"));
        furnish(&dir);
        return "repair".into();
    }
    let toggle = |path: &Path, text: &str| {
        if path.exists() {
            let _ = fs::remove_file(path);
            "removes"
        } else {
            let _ = fs::write(path, text);
            "adds"
        }
    };
    let names = ["e0", "e1", "e2.js", "e3.js", "e4.txt"];
    let which = r.below(100);
    match which {
        0..36 => {
            let name = r.of(&names);
            format!("{} {name}", toggle(&dir.join(name), "1"))
        }
        36..42 => {
            let (a, b) = (r.of(&names), r.of(&names));
            let _ = fs::rename(dir.join(a), dir.join(b));
            format!("renames {a} {b}")
        }
        42..45 => format!("{} flag", toggle(&dir.join("flag"), "1")),
        // Resolved before the file that the import finds now.
        45..48 => format!("{} ext.js", toggle(&dir.join("ext.js"), "module.exports=1;")),
        48..51 => format!("{} vx.mjs", toggle(&dir.join("vx.mjs"), "export default 1;")),
        51..54 => {
            let sub = dir.join("sub");
            if sub.exists() && r.below(3) == 0 {
                let _ = fs::remove_dir_all(sub);
                "removes sub".into()
            } else {
                let _ = fs::create_dir(&sub);
                let name = r.of(&names);
                format!("sub {} {name}", toggle(&sub.join(name), "1"))
            }
        }
        54..57 => {
            let (e, was) = (dir.join("e1"), dir.join("e1").is_dir());
            let _ = fs::remove_file(&e).or_else(|_| fs::remove_dir(&e));
            let _ = if was { fs::write(&e, "1") } else { fs::create_dir(&e) };
            "turns e1".into()
        }
        57..60 => {
            // The inode is often the one of before.
            let _ = fs::remove_dir_all(&dir);
            furnish(&dir);
            if r.below(2) == 0 {
                let _ = fs::write(dir.join("e0"), "1");
            }
            "makes the folder again".into()
        }
        60..62 => {
            let aside = root.join(format!(".build/aside{n}"));
            let _ = fs::rename(&dir, aside);
            furnish(&dir);
            "replaces the folder".into()
        }
        62..64 => {
            let real = root.join("node_modules/real");
            furnish(&real);
            let _ = fs::write(real.join("e0"), "1");
            let _ = fs::remove_dir_all(&dir);
            let _ = symlink("../node_modules/real", &dir);
            "links the folder".into()
        }
        64..66 => {
            let link = dir.join("e4.txt");
            let _ = fs::remove_file(&link);
            let _ = symlink(r.of(&["data.txt", "nowhere", "sub"]), link);
            "adds a link".into()
        }
        66..68 => {
            for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
                let _ = fs::remove_file(e.path()).or_else(|_| fs::remove_dir_all(e.path()));
            }
            "empties".into()
        }
        68..70 => {
            let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0));
            "makes it unreadable".into()
        }
        70..72 => {
            let _ = fs::remove_dir_all(&dir);
            "removes the folder".into()
        }
        72..76 => {
            let name = r.of(&names);
            toggle(&root.join(".build/other").join(name), "1");
            let name = r.of(&names);
            toggle(&dir.join(name), "1");
            "two folders".into()
        }
        76..80 => {
            let name = r.of(&names);
            format!(
                "other {} {name}",
                toggle(&root.join(".build/other").join(name), "1")
            )
        }
        80..83 => {
            toggle(&root.join(".build/beside"), "1");
            "parent".into()
        }
        83..85 => {
            let _ = fs::create_dir_all(dir.join(".git"));
            let _ = Command::new("git").arg("init").arg("-q").current_dir(&dir).status();
            "nested repository".into()
        }
        85..87 => format!(
            "{} package.json",
            toggle(&dir.join("package.json"), r#"{"type":"commonjs"}"#)
        ),
        87..90 => {
            let dep = dir.join("node_modules/dep");
            if dep.exists() {
                let _ = fs::remove_dir_all(dir.join("node_modules"));
            } else {
                let _ = fs::create_dir_all(&dep);
                let _ = fs::write(
                    dep.join("package.json"),
                    r#"{"name":"dep","version":"2.0.0","type":"module","main":"index.js"}"#,
                );
                let _ = fs::write(dep.join("index.js"), "export default 1;");
            }
            "nested package".into()
        }
        90..92 => format!(
            "{} a test",
            toggle(
                &dir.join("in.test.mjs"),
                "import {test} from 'vitest';test('t',()=>{});"
            )
        ),
        92..94 => format!(
            "{} a config",
            toggle(&dir.join("vitest.config.mjs"), "export default {};")
        ),
        94..95 => format!("{} dx.js", toggle(&dir.join("dx.js"), "export default 1;")),
        95..97 => {
            let text = r.of(&["ab", "a"]);
            let _ = fs::write(dir.join("data.txt"), text);
            "rewrites data.txt".into()
        }
        _ => {
            let text = r.of(&["export default 2;", "export default 1;"]);
            let _ = fs::write(dir.join("mod.mjs"), text);
            "rewrites mod.mjs".into()
        }
    }
}

/// Beside it, sometimes: an edit, a commit, a rebuild in place.
fn beside(r: &mut Random, root: &Path) -> String {
    let mut said = String::new();
    if r.below(6) == 0 {
        fs::write(root.join(".build/out.txt"), r.of(&["ab", "ab", "a"])).unwrap();
        said += "+output";
    }
    if r.below(6) == 0 {
        let name = format!("v{}.mjs", r.below(FILLERS));
        let text = r.of(&["export default 2;", "export default 1;", "export default 4;"]);
        fs::write(root.join(name), text).unwrap();
        said += "+edit";
    }
    if r.below(5) == 0 {
        let args: &[&str] = match r.below(2) {
            0 => &["commit", "--allow-empty", "-qm", "next"],
            _ => &["commit", "--allow-empty", "-qam", "next"],
        };
        let mut all = vec!["-c", "user.name=T", "-c", "user.email=t@example.org"];
        all.extend(args);
        crate::common::git(root, &all);
        said += "+commit";
    }
    said
}

fn hunt(world: &str, seed: u64, steps: usize, two: bool) -> Hunt {
    let repo = repo(world);
    let mut roots = vec![repo.root.clone()];
    if two {
        let peer = repo.linked();
        ignored(&peer);
        roots.push(peer);
        // Commits on a detached head take the full way.
        crate::common::git(&roots[1], &["checkout", "-qb", "peer"]);
    }
    let mut trees = vec![];
    for (i, root) in roots.into_iter().enumerate() {
        let j = repo.at(&root, &format!("life{i}-0"));
        let truth = plain(&root, world);
        trees.push(Tree {
            root,
            j,
            lives: 0,
            truth,
        });
    }
    let mut h = Hunt {
        world: world.into(),
        repo,
        trees,
        start: Instant::now(),
        skew: 0,
        colds: 0,
        faults: vec![],
        blind: Default::default(),
        counts: Default::default(),
    };
    let mut r = Random::seeded(seed);
    let none = |cold: Result<Map<String>, String>| cold;
    for at in 0..h.trees.len() {
        // Its runs teach what is read, so no cold keys are known yet.
        let until = Instant::now() + Duration::from_secs(90);
        loop {
            h.turn(at);
            let e = h.trees[at].j.engine();
            let files = e.status().files;
            if e.control().ready && !files.is_empty() && files.iter().all(|f| f.current) {
                break;
            }
            assert!(Instant::now() < until, "{:?}", e.status());
        }
        let cold = h.cold(at);
        let (_, says) = h.stored(at);
        eprintln!(
            "{world} seed {seed} tree {at}: {} files, {} fail at the start",
            says.len(),
            says.values().filter(|v| !**v).count()
        );
        h.check(at, &cold, "at the start");
    }
    let began = Instant::now();
    for n in 0..steps {
        let at = r.below(h.trees.len());
        let root = h.trees[at].root.clone();
        let mut did = act(&mut r, &root, n);
        did += &beside(&mut r, &root);
        // How the engine hears of it: a due look, a hook, or the file events.
        let how = r.of(&["look", "look", "hook", "events"]);
        let mut late = r.below(6) == 0;
        let mut narrow = None;
        let mut saved = false;
        let until = Instant::now() + Duration::from_secs(3);
        if how == "look" {
            h.trees[at].j.engine_mut().reconcile();
        }
        let before = h.stored(at).1;
        while !saved && Instant::now() < until {
            let now = h.now();
            let j = &mut h.trees[at].j;
            if j.engine().pending().is_none() {
                j.sync_shared().unwrap();
                if how == "hook" && j.engine().control().ready {
                    let _ = j.engine_mut().confirm_inputs(epoch());
                } else {
                    j.engine_mut().step(now, epoch()).unwrap();
                }
            }
            let revision = matches!(j.engine().pending(), Some((_, Write::Revision(_))));
            if revision {
                narrow = j.engine().pending_withdrawal().map(|f| f.len());
                saved = j.engine().pending_pass_changed();
                if late && saved {
                    // Something moves between the look and its save.
                    did += &format!(" then {}", act(&mut r, &root, 1000 + n));
                    h.trees[at].j.engine_mut().reconcile();
                }
            }
            h.turn(at);
        }
        if late && saved {
            // Only a look that began after the last change can know of it.
            narrow = None;
            let until = Instant::now() + Duration::from_secs(20);
            h.trees[at].j.engine_mut().reconcile();
            while Instant::now() < until {
                let j = &mut h.trees[at].j;
                if j.engine().pending().is_none() {
                    let now = h.start.elapsed().as_millis() as u64 + h.skew + 1;
                    j.engine_mut().step(now, epoch()).unwrap();
                    if matches!(j.engine().pending(), Some((_, Write::Revision(_)))) {
                        narrow = j.engine().pending_withdrawal().map(|f| f.len());
                        h.turn(at);
                        break;
                    }
                }
                h.turn(at);
            }
        } else {
            late = false;
        }
        // The disk is quiet now. What does the store say at this moment?
        let after = h.stored(at).1;
        h.trees[at].truth = plain(&root, world);
        let cold = none(h.cold(at));
        let kind = match narrow {
            _ if !saved => "unnoticed",
            Some(_) => "narrow",
            None => "full",
        };
        let when = format!(
            "[{world} seed {seed} step {n} tree {at}: {did}; by {how}, {kind} {narrow:?}{}, kept {} of {}]",
            if late { ", late" } else { "" },
            after.len(),
            before.len()
        );
        eprintln!("{when} {}", cold.as_ref().map_or_else(|e| e.clone(), |_| String::new()));
        h.count(format!("steps {kind}"), 1);
        let word = did.split([' ', '+']).next().unwrap_or("").to_owned();
        h.count(format!("  {kind}: {word}"), 1);
        if saved {
            h.count(format!("kept directly after, {kind}"), after.len());
            // Before anything else happens: what a status reads now.
            let faults = h.faults.len();
            h.check(at, &cold, &when);
            let new = h.faults.len() - faults;
            h.count("FAULTS directly after", new);
        }
        match r.below(9) {
            // The daemon goes before the list is saved.
            0 => {
                h.restart(at, true);
                h.count("restarts, killed", 1);
            }
            1 => {
                h.restart(at, false);
                h.count("restarts", 1);
            }
            // The next change comes into the listing or the keys.
            2 | 3 => {
                for _ in 0..r.below(60) {
                    h.turn(at);
                }
                h.count("next change into the listing", 1);
                continue;
            }
            _ => (),
        }
        if !saved {
            h.trees[at].j.engine_mut().reconcile();
        }
        // Only the pass over this disk ends what was unnoticed.
        if !saved {
            let until = Instant::now() + Duration::from_secs(10);
            while !h.turn(at) && Instant::now() < until {}
        }
        if h.settle(at, &cold, &when) {
            h.count("settled", 1);
            let (keys, says) = h.stored(at);
            let missing: BTreeSet<_> = keys.keys().filter(|k| !says.contains_key(*k)).collect();
            if !missing.is_empty() {
                h.count("settled without a result", missing.len());
            }
        } else {
            h.count("not settled", 1);
        }
        if two {
            // The other one hears of the results and reads.
            for _ in 0..30 {
                h.turn(1 - at);
            }
        }
    }
    eprintln!("{world} seed {seed}: {steps} steps in {:?}", began.elapsed());
    h
}

#[test]
#[ignore = "requires paired Node executables"]
fn random_moves() {
    let world = var("HUNT_WORLD", "vitest");
    let seed: u64 = var("HUNT_SEED", "1").parse().unwrap();
    let steps: usize = var("HUNT_STEPS", "10").parse().unwrap();
    let two = var("HUNT_TWO", "0") == "1";
    let h = hunt(&world, seed, steps, two);
    for (what, n) in &h.counts {
        eprintln!("COUNT {what}: {n}");
    }
    eprintln!("BLIND (the cold key is the same) {:?}", h.blind);
    eprintln!("SUMMARY {} seed {seed}: {} faults, {} cold engines", h.world, h.faults.len(), h.colds);
    for f in h.faults.iter().take(40) {
        eprintln!("FAULT {f}");
    }
    let clean = h.faults.is_empty();
    for tree in h.trees {
        let _ = fs::set_permissions(tree.root.join(L), fs::Permissions::from_mode(0o755));
        let _ = tree.j.retire();
    }
    assert!(clean);
}

/// Ten new files in a folder that one of 40 test files lists.
#[test]
#[ignore = "a measurement on Linux"]
fn cost_of_ten_new_files() {
    let repo = Repo::init(|root| {
        let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let put = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
        put(
            "squeal.config.json",
            &format!(
                r#"{{"nodeTest":[{{"name":"app","node":"{node}","include":["*.test.mjs"]}}],
                "baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
            ),
        );
        put(".gitignore", "node_modules/\n.build/\n");
        fs::create_dir(root.join("node_modules")).unwrap();
        fs::create_dir_all(root.join(L)).unwrap();
        for i in 0..39 {
            put(&format!("t{i}.test.mjs"), PASS);
        }
        put(
            "list.test.mjs",
            "import test from 'node:test';import fs from 'node:fs';test('t',()=>{fs.readdirSync('.build/listed')});",
        );
    });
    let mut j = repo.start("own");
    let start = Instant::now();
    let current = |j: &mut Journal, saves: &mut Vec<Option<usize>>| {
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            assert!(Instant::now() < until);
            if j.engine().pending().is_none() {
                j.sync_shared().unwrap();
                let now = start.elapsed().as_millis() as u64 + 1 + 400_000 * saves.len() as u64;
                j.engine_mut().step(now, epoch()).unwrap();
                if matches!(j.engine().pending(), Some((_, Write::Revision(_))))
                    && j.engine().pending_pass_changed()
                {
                    saves.push(j.engine().pending_withdrawal().map(|f| f.len()));
                }
            }
            if j.engine().pending().is_some() {
                j.poll(epoch()).unwrap();
            }
            let files = j.engine().status().files;
            if j.engine().control().ready && files.len() == 40 && files.iter().all(|f| f.current) {
                return;
            }
            thread::sleep(Duration::from_millis(1));
        }
    };
    let mut saves = vec![];
    current(&mut j, &mut saves);
    thread::sleep(Duration::from_secs(1));
    let read = || {
        let io = fs::read_to_string("/proc/self/io").unwrap();
        let wchar: u64 = io.lines().find_map(|l| l.strip_prefix("wchar: ")).unwrap().parse().unwrap();
        let stat = fs::read_to_string("/proc/self/stat").unwrap();
        let f: Vec<i64> = stat.rsplit(") ").next().unwrap().split(' ').filter_map(|v| v.parse().ok()).collect();
        let all = fs::read_to_string("/proc/stat").unwrap();
        let steal: u64 = all.lines().next().unwrap().split_whitespace().nth(8).unwrap().parse().unwrap();
        // Of `stat` after the state letter: utime stime cutime cstime.
        (repo.writer.stats().committed_changes, wchar, (f[10] + f[11]) as u64 * 10, (f[12] + f[13]) as u64 * 10, steal * 10)
    };
    let (before, began) = (read(), Instant::now());
    saves.clear();
    for i in 0..10 {
        fs::write(repo.root.join(L).join(format!("n{i}")), "1").unwrap();
        j.engine_mut().reconcile();
        // Not taken for current before the look.
        while j.engine().pending().is_none() {
            let now = start.elapsed().as_millis() as u64 + 1 + 400_000 * saves.len() as u64;
            j.engine_mut().step(now, epoch()).unwrap();
        }
        saves.push(j.engine().pending_withdrawal().map(|f| f.len()));
        current(&mut j, &mut saves);
    }
    let after = read();
    eprintln!(
        "COST rows {} logical bytes {} cpu ms {} children ms {} steal ms {} wall ms {} withdrawn {saves:?}",
        after.0 - before.0,
        after.1 - before.1,
        after.2 - before.2,
        after.3 - before.3,
        after.4 - before.4,
        began.elapsed().as_millis()
    );
    j.retire().unwrap();
}

/// One change at a time, each from a settled state, and what the store says
/// directly after the withdrawal, after a kill at that moment and at the end.
#[test]
#[ignore = "requires pnpm install"]
fn directed() {
    let world = var("HUNT_WORLD", "vitest");
    let acts: [(&str, &[(&str, &str)]); 9] = [
        ("one more entry", &[("e9", "1")]),
        ("vx.mjs beside vx.js", &[("vx.mjs", "export default 1;")]),
        ("ext.js beside ext.json", &[("ext.js", "module.exports=1;")]),
        ("dx.js beside dx/index.js", &[("dx.js", "export default 1;")]),
        ("__mocks__/mk.mjs", &[("__mocks__/mk.mjs", "export default 1;")]),
        ("package.json", &[("package.json", "{\"type\":\"commonjs\"}")]),
        (
            "node_modules/dep",
            &[
                ("node_modules/dep/package.json", "{\"name\":\"dep\",\"version\":\"2.0.0\",\"type\":\"module\",\"main\":\"index.js\"}"),
                ("node_modules/dep/index.js", "export default 1;"),
            ],
        ),
        ("a test file", &[("in.test.mjs", "import {test} from 'vitest';test('t',()=>{});")]),
        ("flag", &[("flag", "1")]),
    ];
    let mut bad = vec![];
    for (name, files) in acts {
        for killed in [false, true] {
            let mut h = hunt(&world, 1, 0, false);
            let root = h.trees[0].root.clone();
            for (file, text) in files {
                let to = root.join(L).join(file);
                fs::create_dir_all(to.parent().unwrap()).unwrap();
                fs::write(to, text).unwrap();
            }
            h.trees[0].truth = plain(&root, &world);
            let cold = h.cold(0);
            h.trees[0].j.engine_mut().reconcile();
            let mut narrow = None;
            loop {
                let now = h.now();
                let j = &mut h.trees[0].j;
                j.engine_mut().step(now, epoch()).unwrap();
                if matches!(j.engine().pending(), Some((_, Write::Revision(_)))) {
                    narrow = j.engine().pending_withdrawal().map(|f| f.len()).or(narrow);
                    break;
                }
            }
            h.turn(0);
            let began = Instant::now();
            let id = h.trees[0].j.engine().worktree().to_owned();
            if killed {
                h.restart(0, true);
            }
            let wrong = |h: &Hunt| -> Vec<String> {
                let (_, says) = h.stored(0);
                let truth = &h.trees[0].truth;
                says.iter().filter(|(f, v)| truth.get(*f) != Some(*v)).map(|(f, v)| format!("{f} pass={v}")).collect()
            };
            let (keys, says) = h.stored(0);
            let old: Vec<_> = says
                .keys()
                .filter(|f| cold.as_ref().is_ok_and(|c| c.get(*f) != keys.get(*f)))
                .cloned()
                .collect();
            let first = wrong(&h);
            let mut last = first.clone();
            let mut until = 0;
            while began.elapsed() < Duration::from_secs(15) && !last.is_empty() {
                h.turn(0);
                last = wrong(&h);
                until = began.elapsed().as_millis();
            }
            h.settle(0, &cold, "directed");
            let end = wrong(&h);
            eprintln!(
                "DIRECTED {world}: {name}, killed {killed}: withdrawn {narrow:?}, kept {}, wrong directly after {first:?} for {until} ms, keys unlike a cold engine {old:?}, wrong at the end {end:?} ({id})",
                says.len()
            );
            if !first.is_empty() || !old.is_empty() {
                bad.push(format!("{name} {first:?} {old:?}"));
            }
            let _ = h.trees.pop().unwrap().j.retire();
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
