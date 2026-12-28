//! 032-1096. Vitest reads the env files once, as it starts, and so does its
//! process. A change of one needs a new process, and moves every key.
use super::linked_modules::vitest;
use super::*;
use std::{os::unix::fs::symlink, path::Path};

const MODULES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules");
/// How a project gets a value from its env files to its test.
const FORMS: [(&str, &str, &str); 3] = [
    (
        "vite",
        "export default {test:{include:['*.spec.mjs']}};",
        "import.meta.env.VITE_WORD",
    ),
    (
        "option",
        "import {loadEnv} from 'vite';export default ({mode})=>({test:{include:['*.spec.mjs'],env:loadEnv(mode,process.cwd(),'')}});",
        "process.env.VITE_WORD",
    ),
    // `import "dotenv/config"`: a process runs a package once.
    (
        "package",
        "import 'words/load';export default {test:{include:['*.spec.mjs']}};",
        "process.env.VITE_WORD",
    ),
];
const LOAD: &str = "import {readFileSync} from 'node:fs';import {parseEnv} from 'node:util';
for(const f of ['.env.local','.env'])try{for(const [k,v] of Object.entries(parseEnv(readFileSync(f,'utf8'))))process.env[k]??=v}catch{}";

fn project(name: &str, version: &str, (_, config, value): (&str, &str, &str)) -> Scratch {
    let t = vitest(name);
    t.write(".gitignore", "node_modules\n*.local\n");
    t.write("vitest.config.mjs", config);
    t.write("a.spec.mjs", &spec(value));
    let words = t.0.join("repo/node_modules/words");
    fs::create_dir_all(&words).unwrap();
    fs::write(words.join("load.js"), LOAD).unwrap();
    let manifest =
        r#"{"name":"words","version":"1.0.0","type":"module","exports":{"./load":"./load.js"}}"#;
    fs::write(words.join("package.json"), manifest).unwrap();
    let modules = t.0.join("node_modules");
    fs::create_dir_all(&modules).unwrap();
    let real = Path::new(MODULES).join(version).canonicalize().unwrap();
    // Vite is no package of this repository, but one beside its Vitest.
    symlink(real.parent().unwrap().join("vite"), modules.join("vite")).unwrap();
    symlink(real, modules.join("vitest")).unwrap();
    t
}
/// The name of its only test says what the run saw.
fn spec(value: &str) -> String {
    format!("import {{expect,it}} from 'vitest';it('v',()=>expect({value}??'none').toBe('none'));")
}

/// An engine, and each host process that it has had.
struct Live(WorktreeEngine, Instant, Vec<i64>);
impl Live {
    fn start(t: &Scratch) -> Self {
        let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        Self(e, Instant::now(), vec![])
    }
    fn step(&mut self) -> Option<ResultBatch> {
        let batch = pump(&mut self.0, self.1.elapsed().as_millis() as u64);
        for host in self.0.status().hosts {
            if !self.2.contains(&host) {
                self.2.push(host);
            }
        }
        batch
    }
    /// Until every file has a current result of this kind, with no whole look.
    #[track_caller]
    fn ends(&mut self, wanted: &Outcome) {
        let start = Instant::now();
        until_in(30, || {
            self.step();
            let (s, c) = (self.0.status(), self.0.control());
            let ended = !s.files.is_empty()
                && s.files.iter().all(|f| {
                    let known = f.known.as_ref().map(|k| k.states[0].outcome);
                    f.current && known.as_ref() == Some(wanted)
                });
            assert!(
                (ended && c.ready && !c.running) || start.elapsed() < Duration::from_secs(20),
                "{wanted:?} {s:?}"
            );
            ended && c.ready && !c.running
        });
    }
    /// Longer than a second save or a late answer needs to be heard.
    fn rest(&mut self) -> usize {
        let (start, mut runs) = (Instant::now(), 0);
        while start.elapsed() < Duration::from_millis(1500) {
            runs += usize::from(self.step().is_some());
            std::thread::sleep(Duration::from_millis(4));
        }
        runs
    }
}

/// Created, edited, put back, deleted: each is a new result, from one new
/// process.
fn follows(version: &str, form: usize) {
    let form = FORMS[form];
    for name in [".env", ".env.local"] {
        let t = project(&format!("env-{}{name}", form.0), version, form);
        let mut live = Live::start(&t);
        live.ends(&Outcome::Pass);
        let none = live.0.status().files[0].key.clone();
        assert_eq!(live.2.len(), 1);
        let steps = [
            (Some("VITE_WORD=one\n"), Outcome::Fail),
            (Some("VITE_WORD=none\n"), Outcome::Pass),
            (Some("VITE_WORD=two\n"), Outcome::Fail),
            (None, Outcome::Pass),
        ];
        for (n, (text, wanted)) in steps.iter().enumerate() {
            match text {
                Some(text) => t.write(name, text),
                None => fs::remove_file(t.0.join("repo").join(name)).unwrap(),
            }
            live.ends(wanted);
            assert_eq!(live.2.len(), n + 2, "{name} {text:?}: {:?}", live.2);
        }
        assert_eq!(live.0.status().files[0].key, none, "{name}");
        live.0.shutdown().unwrap();
    }
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_5_follows_env_files_in_its_own_variables() {
    follows("vitest", 0);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_5_follows_env_files_that_its_configuration_loads() {
    follows("vitest", 1);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_5_follows_env_files_that_a_package_loads_once() {
    follows("vitest", 2);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_4_follows_env_files_in_its_own_variables() {
    follows("vitest-4.1", 0);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_4_follows_env_files_that_its_configuration_loads() {
    follows("vitest-4.1", 1);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_4_follows_env_files_that_a_package_loads_once() {
    follows("vitest-4.1", 2);
}

/// Three projects have the same file, and an editor saves in several steps.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn one_save_starts_one_process_for_all_projects() {
    let projects = "export default {test:{projects:['one','two','three'].map(name=>({test:{name,include:['*.spec.mjs']}}))}};";
    let t = project("env-one-save", "vitest", ("", projects, FORMS[0].2));
    let mut live = Live::start(&t);
    live.ends(&Outcome::Pass);
    assert_eq!((live.0.status().files.len(), live.2.len()), (3, 1));
    // A new file under another name, then moved over the old one.
    t.write(".env.tmp", "VITE_WORD=one\n");
    fs::rename(t.0.join("repo/.env.tmp"), t.0.join("repo/.env")).unwrap();
    live.ends(&Outcome::Fail);
    assert_eq!((live.rest(), live.2.len()), (0, 2));
    // Emptied, then written.
    t.write(".env", "");
    t.write(".env", "VITE_WORD=none\n");
    live.ends(&Outcome::Pass);
    assert_eq!((live.rest(), live.2.len()), (0, 3));
    // The same bytes again are no change.
    t.write(".env", "VITE_WORD=none\n");
    live.rest();
    live.ends(&Outcome::Pass);
    assert_eq!(live.2.len(), 3);
    live.0.shutdown().unwrap();
}

/// A result of a run that began before the change belongs to no key of after.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_a_change_overtakes_leaves_no_result() {
    let t = project("env-overtaken", "vitest", FORMS[0]);
    let at = t.0.to_str().unwrap();
    t.write("a.spec.mjs", &format!(
        "import {{expect,it}} from 'vitest';import fs from 'node:fs';it('v',async()=>{{const seen=import.meta.env.VITE_WORD??'none';fs.writeFileSync('{at}/began','');for(let i=0;i<400&&!fs.existsSync('{at}/go');++i)await new Promise(r=>setTimeout(r,10));expect(seen).toBe('none')}});"
    ));
    let mut live = Live::start(&t);
    until(|| {
        live.step();
        t.0.join("began").exists()
    });
    let before = live.0.status().revision;
    t.write(".env.local", "VITE_WORD=one\n");
    until(|| {
        live.step();
        live.0.status().revision > before
    });
    fs::write(t.0.join("go"), "").unwrap();
    let mut batch = None;
    until(|| {
        batch = live.step();
        batch.is_some()
    });
    assert_eq!(batch.unwrap().files[0].decision, Decision::Stale);
    live.ends(&Outcome::Fail);
    live.0.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_while_nothing_runs_and_another_worktree_have_keys_of_their_own() {
    let key = |t: &Scratch, wanted| {
        let mut live = Live::start(t);
        live.ends(wanted);
        let key = live.0.status().files[0].key.clone();
        live.0.shutdown().unwrap();
        key
    };
    let [one, two] = ["env-one", "env-two"].map(|name| project(name, "vitest", FORMS[0]));
    let none = key(&one, &Outcome::Pass);
    assert_eq!(none, key(&two, &Outcome::Pass));
    one.write(".env.local", "VITE_WORD=one\n");
    let changed = key(&one, &Outcome::Fail);
    two.write(".env.local", "VITE_WORD=none\n");
    let other = key(&two, &Outcome::Pass);
    assert!(none != changed && changed != other && other != none);
    one.write(".env.local", "VITE_WORD=none\n");
    assert_eq!(other, key(&one, &Outcome::Pass));
}

/// 032-585: it runs ever more seldom, and says why. Without an end it would
/// start a new process with every run.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_that_writes_an_env_file_with_every_run_rests() {
    for (name, body) in [
        (".env", "fs.writeFileSync('.env','A='+Date.now())"),
        (
            ".env.local",
            "fs.writeFileSync('.env.local','A='+Date.now())",
        ),
        (".env.local", "fs.writeFileSync('.env.local','A=1')"),
    ] {
        let t = project(&format!("env-writes-{}", body.len()), "vitest", FORMS[0]);
        t.write(
            "a.spec.mjs",
            &format!(
                "import {{it}} from 'vitest';import fs from 'node:fs';it('v',()=>{{{body}}});"
            ),
        );
        let mut live = Live::start(&t);
        let resting = |live: &mut Live| {
            live.step();
            let known = live.0.status().files.first()?.known.as_ref()?.states[0]
                .summary
                .clone();
            Some(known?.to_string_lossy().contains("3 runs in a row"))
        };
        until_in(30, || resting(&mut live).unwrap_or(false));
        assert_eq!(live.rest(), 0, "{body}");
        let status = live.0.status();
        assert_eq!(status.files[0].phase, Some(Phase::Unknown), "{body}");
        let why = status.files[0].known.as_ref().unwrap().states[0]
            .summary
            .clone();
        let why = why.unwrap().to_string_lossy().into_owned();
        assert!(
            why.contains(name) && live.2.len() <= 4,
            "{body}: {why} {:?}",
            live.2
        );
        live.0.shutdown().unwrap();
    }
}
