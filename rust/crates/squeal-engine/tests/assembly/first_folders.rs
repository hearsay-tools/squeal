//! 032-566. A run that lists a folder for the first time is stored if the
//! folder had the same names from before the run until now. The names that a
//! test sees while it runs are the only judge: a pass must never outlive them.
use super::{discovery::busy::now, *};
use squeal_engine::assembly::FileStatus;
use std::path::Path;

#[path = "first_folders/looks.rs"]
mod looks;
#[path = "first_folders/rounds.rs"]
mod rounds;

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
    /// The first run of the test is open and has not listed anything yet.
    fn new(name: &str, from: &str, prepare: fn(&Path)) -> Self {
        Self::knowing(name, &lister(from), Seed::default(), prepare)
    }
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

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_listed_a_new_folder_is_not_run_again() {
    let cases = [
        ("parts", "one,sub"),
        ("parts/sub", "two"),
        ("parts/**", "one,sub,sub/two"),
    ];
    for (n, (from, names)) in cases.into_iter().enumerate() {
        let mut b = Bed::new(&format!("folder{n}"), from, |_| ());
        let sent = b.file().key.clone();
        b.lists();
        // What moves elsewhere, or in a file of the folder, is no name of it.
        b.t.write("parts/one", "2");
        b.look(true);
        b.ends();
        assert_eq!(b.decisions(), [Decision::Accepted], "{from}");
        assert_eq!(b.seen(), [names]);
        assert_ne!(b.file().key, sent);
        // The names are in the key: a new one runs the test again.
        b.t.write("parts/sub/new", "");
        b.t.write("parts/new", "");
        b.e.reconcile();
        b.until(|b| b.decisions().len() == 2);
        assert!(b.seen()[1].contains("new"), "{:?}", b.seen());
        b.e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_moved_during_the_run_is_listed_again() {
    moved("parts/sub");
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_tree_that_moved_during_the_run_is_listed_again() {
    moved("parts/**");
}

/// What happens to the folder before the test lists it, and after. The first
/// run is refused, and the one that counts saw what is there.
fn moved(from: &str) {
    type Step = fn(&Path);
    const NOTHING: Step = |_| ();
    fn put(repo: &Path, name: &str) {
        fs::write(repo.join(name), "").unwrap();
    }
    fn gone(repo: &Path, name: &str) {
        fs::remove_file(repo.join(name)).unwrap();
    }
    fn mv(repo: &Path, from: &str, to: &str) {
        fs::rename(repo.join(from), repo.join(to)).unwrap();
    }
    fn swap(repo: &Path) {
        mv(repo, "parts", "aside.out");
        fs::create_dir_all(repo.join("parts/sub")).unwrap();
        put(repo, "parts/other");
        put(repo, "parts/sub/other");
    }
    fn back(repo: &Path) {
        fs::remove_dir_all(repo.join("parts")).unwrap();
        mv(repo, "aside.out", "parts");
    }
    let cases: [(&str, Step, Step); 11] = [
        ("a name comes", NOTHING, |r| put(r, "parts/sub/new")),
        ("a name comes first", |r| put(r, "parts/sub/new"), NOTHING),
        ("a name goes", NOTHING, |r| gone(r, "parts/sub/two")),
        (
            "a name is there for the read alone",
            |r| put(r, "parts/sub/new"),
            |r| gone(r, "parts/sub/new"),
        ),
        (
            "an ignored one",
            |r| put(r, "parts/sub/new.out"),
            |r| gone(r, "parts/sub/new.out"),
        ),
        (
            "a name is away for the read alone",
            |r| mv(r, "parts/sub/two", "../two"),
            |r| mv(r, "../two", "parts/sub/two"),
        ),
        (
            "with the time of the folder put back",
            |r| put(r, "parts/sub/new"),
            |r| {
                let dir = fs::File::open(r.join("parts/sub")).unwrap();
                let time = dir.metadata().unwrap().modified().unwrap();
                gone(r, "parts/sub/new");
                dir.set_modified(time).unwrap();
            },
        ),
        ("another folder in its place", swap, back),
        (
            "a link in its place",
            |r| {
                swap(r);
                mv(r, "parts", "other.out");
                std::os::unix::fs::symlink("other.out", r.join("parts")).unwrap();
            },
            |r| {
                gone(r, "parts");
                mv(r, "aside.out", "parts");
            },
        ),
        ("a new empty folder", NOTHING, |r| {
            fs::create_dir(r.join("parts/sub/empty")).unwrap();
        }),
        ("the folder is made again", NOTHING, |r| {
            fs::remove_dir_all(r.join("parts/sub")).unwrap();
            fs::create_dir(r.join("parts/sub")).unwrap();
            put(r, "parts/sub/two");
        }),
    ];
    for (n, (what, before, after)) in cases.into_iter().enumerate() {
        // The engine learns of it at each step, or only at the end.
        for looks in [false, true] {
            let deep = from.ends_with('*');
            let what = format!("{what}, {from}, looks {looks}");
            let mut b = Bed::new(&format!("during{n}{deep}{looks}"), from, |_| ());
            before(&b.repo());
            b.look(looks);
            b.lists();
            b.look(looks);
            after(&b.repo());
            b.look(looks);
            b.ends();
            let said = b.decisions();
            assert!(said.len() > 1, "{what}: {said:?}, {:?}", b.seen());
            let refused = &said[..said.len() - 1];
            assert!(!refused.contains(&Decision::Accepted), "{what}: {said:?}");
            let mut names = vec![];
            let dir = if deep { "parts" } else { from };
            walk(&b.repo().join(dir), "", deep, &mut names);
            names.sort();
            assert_eq!(b.seen().last().unwrap(), &names.join(","), "{what}");
            b.e.shutdown().unwrap();
        }
    }
}

fn walk(dir: &Path, base: &str, deep: bool, names: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = format!("{base}{}", entry.file_name().to_str().unwrap());
        if deep && entry.file_type().unwrap().is_dir() {
            walk(&entry.path(), &format!("{name}/"), deep, names);
        }
        names.push(name);
    }
}

type Change = fn(&Path);

/// Nobody can say what stood in these before the run: another run, as before.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_with_more_than_files_of_git_is_listed_again() {
    let cases: [(&str, Change); 4] = [
        ("an ignored file", |r| {
            fs::write(r.join("parts/kept.out"), "").unwrap();
        }),
        ("an empty folder", |r| {
            fs::create_dir(r.join("parts/empty")).unwrap();
        }),
        ("a nested repository", |r| {
            let dir = r.join("parts/nested.out");
            fs::create_dir(&dir).unwrap();
            let git = Command::new("git").arg("init").arg("-q").arg(&dir).status();
            assert!(git.unwrap().success());
        }),
        ("a folder of ignored files", |r| {
            fs::create_dir(r.join("parts/cache")).unwrap();
            fs::write(r.join("parts/cache/kept.out"), "").unwrap();
        }),
    ];
    for (n, (what, prepare)) in cases.into_iter().enumerate() {
        let mut b = Bed::new(&format!("more{n}"), "parts", prepare);
        b.lists();
        b.ends();
        let twice = [Decision::Stale, Decision::Accepted];
        assert_eq!(b.decisions(), twice, "{what}");
        b.e.shutdown().unwrap();
    }
}

/// Neither is ever stored, so not in the first run either.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_cannot_be_listed_here_gives_no_result() {
    let link: fn(&Path) = |r| std::os::unix::fs::symlink("parts", r.join("link")).unwrap();
    let linked: fn(&Path) = |r| std::os::unix::fs::symlink("sub", r.join("parts/link")).unwrap();
    for (n, (from, prepare)) in [("link", link), ("link/sub", link), ("parts/**", linked)]
        .into_iter()
        .enumerate()
    {
        let mut b = Bed::new(&format!("link{n}"), from, prepare);
        b.lists();
        fs::remove_file(b.t.0.join("stay")).unwrap();
        b.until(|b| b.file().phase == Some(Phase::Unknown));
        assert!(b.decisions().len() > 1);
        assert!(!b.decisions().contains(&Decision::Accepted), "{from}");
        b.e.shutdown().unwrap();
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
