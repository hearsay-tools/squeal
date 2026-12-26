//! 032-566. What the first run of a test did not find, and what the folder it
//! looked in says of it. What a test sees while it runs is the only judge: a
//! pass must never outlive it.
use super::{discovery::busy::now, *};
use squeal_engine::assembly::FileStatus;
use std::path::Path;

const TEST: &str = "a.test.mjs";

/// Lists `from` when it may, writes down what it saw, and ends when it may.
fn lister(from: &str) -> String {
    let (dir, recursive) = match from.strip_suffix("**") {
        Some(dir) => (dir, true),
        None => (from, false),
    };
    format!(
        "import {{it}} from 'vitest';import fs from 'node:fs';
const gone=async(f)=>{{while(fs.existsSync(f))await new Promise(r=>setTimeout(r,5));}};
it('t',{{timeout:30000}},async()=>{{fs.writeFileSync('../at','');await gone('../hold');
let v;try{{v=fs.readdirSync('{dir}',{{recursive:{recursive}}}).sort().join()}}catch(e){{v=e.code}}
fs.appendFileSync('../seen',v+'\\n');fs.writeFileSync('../read','');await gone('../stay');}});"
    )
}

struct Bed {
    t: Scratch,
    e: WorktreeEngine,
    batches: Vec<ResultBatch>,
}

fn project(t: &Scratch) {
    super::discovery::install(t);
    t.write(".gitignore", "node_modules/\n*.out\n");
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:1}};",
    );
}
fn commit(repo: &Path) {
    for args in [&["add", "."][..], &["commit", "-qm", "base"]] {
        let mut git = Command::new("git");
        git.args(["-c", "user.name=T", "-c", "user.email=t@example.org"]);
        let git = git.args(args).current_dir(repo);
        assert!(git.output().unwrap().status.success());
    }
}

impl Bed {
    /// The first run of the test is open and has not looked at anything yet.
    fn knowing(name: &str, test: &str, seed: Seed, prepare: fn(&Path)) -> Self {
        let t = Scratch::new(name);
        project(&t);
        let repo = t.0.join("repo");
        fs::create_dir_all(repo.join("parts/sub")).unwrap();
        for file in ["parts/one", "parts/sub/two"] {
            t.write(file, "1");
        }
        t.write(TEST, test);
        prepare(&repo);
        commit(&repo);
        for gate in ["hold", "stay"] {
            fs::write(t.0.join(gate), "").unwrap();
        }
        let e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
        let mut bed = Self {
            t,
            e,
            batches: vec![],
        };
        bed.until(|b| b.t.0.join("at").exists());
        bed
    }
    fn repo(&self) -> PathBuf {
        self.t.0.join("repo")
    }
    #[track_caller]
    fn until(&mut self, mut done: impl FnMut(&Self) -> bool) {
        let start = Instant::now();
        until(|| {
            let batch = pump(&mut self.e, now());
            self.batches.extend(batch);
            let ended = done(self);
            assert!(
                ended || start.elapsed() < Duration::from_secs(11),
                "still waiting in {:?}: {:?}, {:?}",
                self.t.0,
                self.decisions(),
                self.e.status(),
            );
            ended
        });
    }
    /// The engine looks at the disk, or it hears of nothing before the end.
    fn look(&mut self, steps: bool) {
        if steps {
            self.e.reconcile();
            let end = Instant::now() + Duration::from_millis(150);
            self.until(|_| Instant::now() > end);
        }
    }
    /// The test lists the folder now.
    fn lists(&mut self) {
        fs::remove_file(self.t.0.join("hold")).unwrap();
        until(|| self.t.0.join("read").exists());
    }
    /// The run ends now, and none after it waits. Until the last is stored.
    #[track_caller]
    fn ends(&mut self) {
        fs::remove_file(self.t.0.join("stay")).unwrap();
        self.until(|b| b.decisions().last() == Some(&Decision::Accepted));
        let file = self.file();
        assert!(file.current, "{file:?}");
        let mut files = self.batches.iter().rev().flat_map(|b| &b.files);
        let last = files.find(|f| f.file.path == TEST).unwrap();
        assert_eq!(last.key, file.key);
    }
    fn file(&self) -> FileStatus {
        let files = self.e.status().files;
        files.into_iter().find(|f| f.file.path == TEST).unwrap()
    }
    fn decisions(&self) -> Vec<Decision> {
        let files = self.batches.iter().flat_map(|b| &b.files);
        let files = files.filter(|f| f.file.path == TEST);
        files.map(|f| f.decision).collect()
    }
    fn seen(&self) -> Vec<String> {
        let seen = fs::read_to_string(self.t.0.join("seen")).unwrap();
        seen.lines().map(str::to_owned).collect()
    }
}

/// Asks for files that another test has asked for before, so the engine knew
/// before the run that they are not there. `also` reads what it did not know.
fn asker(also: bool) -> String {
    let read = if also { "parts/one" } else { "../hold" };
    lister("parts").replace(
        "let v;try{v=fs.readdirSync('parts',{recursive:false}).sort().join()}catch(e){v=e.code}",
        &format!("const v=[fs.existsSync('parts/none'),fs.existsSync('no/such')].join();fs.existsSync('{read}');"),
    )
}
fn asked_before() -> Seed {
    let observed = object! {"observed"=>array![object!{
        "testFile"=>object!{"project"=>"","path"=>"b.test.mjs"},
        "paths"=>array!["no/such", "parts/none"],"directories"=>array![]
    }]};
    Seed {
        observed: Some(observed),
        ..Seed::default()
    }
}
/// The other test, which is never held up.
fn other(repo: &Path) {
    let text = "import {it} from 'vitest';it('t',()=>{});";
    fs::write(repo.join("b.test.mjs"), text).unwrap();
}

/// An absent file is no part of the key, so the key stays the same.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_asked_for_a_known_absent_file_is_not_run_again() {
    for also in [false, true] {
        let mut b = Bed::knowing(
            &format!("absent{also}"),
            &asker(also),
            asked_before(),
            other,
        );
        let sent = b.file().key.clone();
        b.lists();
        b.t.write("parts/sub/new", "");
        b.look(true);
        b.ends();
        assert_eq!(b.decisions(), [Decision::Accepted], "{also}");
        assert_eq!(b.file().key != sent, also);
        // It comes: the test runs again.
        fs::create_dir(b.repo().join("no")).unwrap();
        b.t.write("no/such", "");
        b.e.reconcile();
        b.until(|b| b.decisions().len() == 2);
        assert_eq!(b.seen(), ["false,false", "false,true"]);
        b.e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_known_absent_file_that_was_there_for_the_read_is_asked_for_again() {
    let put = |b: &Bed, name: &str| {
        fs::create_dir_all(b.repo().join("no")).unwrap();
        b.t.write(name, "");
    };
    let gone = |b: &Bed, name: &str| {
        fs::remove_file(b.repo().join(name)).unwrap();
        fs::remove_dir(b.repo().join("no")).unwrap();
    };
    for (n, name) in ["parts/none", "no/such"].into_iter().enumerate() {
        for also in [false, true] {
            for looks in [false, true] {
                let what = format!("{name}, also {also}, looks {looks}");
                let id = format!("flash{n}{also}{looks}");
                let mut b = Bed::knowing(&id, &asker(also), asked_before(), other);
                put(&b, name);
                b.look(looks);
                b.lists();
                b.look(looks);
                gone(&b, name);
                b.look(looks);
                b.ends();
                assert_eq!(b.seen().last().unwrap(), "false,false", "{what}");
                assert!(b.decisions().len() > 1, "{what}: {:?}", b.seen());
                b.e.shutdown().unwrap();
            }
        }
    }
}
