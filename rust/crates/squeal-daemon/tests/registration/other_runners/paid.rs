//! 032-1041. A stop leaves a file `queued`, and the next daemon runs it. It
//! fails, so it runs once more by itself (`second.rs`), for which no claim
//! marks its row. No later publication may take that run for the owed one: its
//! end would leave the row `queued` for good.
use super::*;
use squeal_scheduler::capacity::Capacity;
use std::time::{Duration, Instant};

const COUNT: usize = 9;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Of {
    Node,
    Vitest,
    Jest,
    Pytest,
}

/// Marks each run with one byte beside the checkout, stays in run `n` while
/// `hold<n>` exists, and fails.
fn red(of: Of, dir: &str) -> String {
    let (import, from, limit) = match of {
        Of::Node => ("import test from 'node:test';import", "from", ""),
        Of::Vitest => ("import {test} from 'vitest';import", "from", ",60000"),
        Of::Jest => ("const", "=require(", ",60000"),
        Of::Pytest => {
            return format!(
                "import os, time
def test_works():
    with open('{dir}/runs', 'a') as f: f.write('x')
    n = os.path.getsize('{dir}/runs')
    while os.path.exists('{dir}/hold' + str(n)): time.sleep(.01)
    assert n > {COUNT}
"
            );
        }
    };
    let close = if of == Of::Jest { ")" } else { "" };
    format!(
        "{import} {{appendFileSync,existsSync,statSync}} {from}'node:fs'{close};
test('works',async()=>{{
 appendFileSync('{dir}/runs','x');
 const n=statSync('{dir}/runs').size;
 while(existsSync('{dir}/hold'+n))await new Promise(r=>setTimeout(r,10));
 if(n<={COUNT})throw Error('red');
}}{limit});
"
    )
}

/// Marks each run too, waits, and passes with a file that no listing names.
fn green(of: Of, dir: &str) -> String {
    let (import, from, limit) = match of {
        Of::Node => ("import test from 'node:test';import", "from", ""),
        Of::Vitest => ("import {test} from 'vitest';import", "from", ",60000"),
        Of::Jest => ("const", "=require(", ",60000"),
        Of::Pytest => {
            return format!(
                "import os, time
def test_works():
    with open('{dir}/others', 'a') as f: f.write('x')
    while os.path.exists('{dir}/holdy'): time.sleep(.01)
    assert open('data.txt').read() == '1'
"
            );
        }
    };
    let close = if of == Of::Jest { ")" } else { "" };
    format!(
        "{import} {{appendFileSync,existsSync,readFileSync}} {from}'node:fs'{close};
test('works',async()=>{{
 appendFileSync('{dir}/others','x');
 while(existsSync('{dir}/holdy'))await new Promise(r=>setTimeout(r,10));
 if(readFileSync('data.txt','utf8')!=='1')throw Error('data');
}}{limit});
"
    )
}

/// Two test files. The second one passes.
fn repo(of: Of, beside: Beside) -> (Repo, &'static str, &'static str) {
    let (x, y, project) = match of {
        Of::Node => (
            "x.test.mjs",
            "y.test.mjs",
            r#""nodeTest":[{"name":"app","include":["*.test.mjs"]}],"#,
        ),
        Of::Vitest => ("x.test.mjs", "y.test.mjs", ""),
        Of::Jest => (
            "x.test.js",
            "y.test.js",
            r#""jest":[{"name":"app","config":"jest.config.js"}],"#,
        ),
        Of::Pytest => (
            "test_x.py",
            "test_y.py",
            r#""pytest":[{"name":"app","batchSize":1,"include":["test_*.py"],"python":".venv/bin/python"}],"#,
        ),
    };
    let slots = if beside == Beside::Run { 2 } else { 1 };
    let repo = Repo::init(|root| {
        let home = root.parent().unwrap();
        let write = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
        match of {
            Of::Pytest => {
                python::python(&Scratch(home.into()));
                fs::remove_file(root.join("test_sample.py")).unwrap();
            }
            _ => {
                write(".gitignore", "node_modules\n");
                fs::create_dir(root.join("node_modules")).unwrap();
            }
        }
        match of {
            Of::Vitest => {
                let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules");
                let own = own.join("vitest").canonicalize().unwrap();
                symlink(own, root.join("node_modules/vitest")).unwrap();
                write("package.json", r#"{"type":"module"}"#);
                let config = "export default {test:{cache:false,include:['*.test.mjs']}};";
                write("vitest.config.mjs", config);
            }
            Of::Jest => {
                symlink(jest(home), root.join("node_modules/jest")).unwrap();
                write("package.json", r#"{"name":"kit","private":true}"#);
                let config =
                    "module.exports={testEnvironment:'node',testMatch:['<rootDir>/*.test.js']};";
                write("jest.config.js", config);
            }
            _ => {}
        }
        write(
            "squeal.config.json",
            &format!(
                r#"{{{project}"runner":{{"tierSize":{slots}}},"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}},"lint":{{"enabled":false}}}}"#
            ),
        );
        write(x, &red(of, home.to_str().unwrap()));
        write(y, &green(of, home.to_str().unwrap()));
        write("data.txt", "1");
    });
    (repo, x, y)
}

pub(super) fn jest(home: &Path) -> PathBuf {
    let tmp = home.join("tmp");
    fs::create_dir(&tmp).unwrap();
    let install =
        "import {installJest} from './test/helpers/jest-env.ts'; console.log(installJest(30));";
    let out = Command::new(std::env::var_os("SQUEAL_NODE").unwrap())
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
        .env("TMPDIR", tmp)
        .args(["--import", "tsx", "--input-type=module", "-e", install])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
    let install = PathBuf::from(String::from_utf8(out.stdout).unwrap().trim());
    install.join("node_modules/jest").canonicalize().unwrap()
}

/// Whether the second run is still to come, from its first failure on.
fn looks(repo: &Repo) -> Option<bool> {
    let sql = "SELECT max(value->>'pending') FROM json_each((SELECT value FROM meta WHERE key=?))";
    let key = format!("reruns:{}", id(&repo.root));
    repo.read(|tx| tx.query_row(sql, [key], |r| r.get(0)))
}

/// What makes the engine publish during the second run.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Beside {
    /// The run of another file ends. It began before an edit, so its result
    /// needs a new list. Nothing publishes after it. The background of Vitest
    /// and of Jest has one run at a time.
    Run,
    /// Another file goes. No run follows.
    Removal,
}

/// Up to the second run of a file that a stop had left queued. It stays open.
struct Bed {
    repo: Repo,
    pool: Owners,
    x: &'static str,
    y: &'static str,
}
impl Bed {
    fn new(of: Of, beside: Beside) -> (Self, Handle) {
        let (repo, x, y) = repo(of, beside);
        // Room for both runs beside each other.
        let pool = Owners::new(
            repo.scratch.clone(),
            repo.writer.clone(),
            Capacity::new(4.try_into().unwrap(), 2.try_into().unwrap()),
            temp(&repo),
            Duration::from_secs(30),
        );
        let pool = pool.unwrap();
        let bed = Self { repo, pool, x, y };
        // The stop comes in the first run of the file.
        bed.hold("1");
        if beside == Beside::Run {
            bed.hold("y");
        }
        let h = bed.start();
        wait(|| bed.count("runs") == 1);
        assert!(!h.retire(end()).unwrap().failed);
        assert_eq!(bed.mark().as_deref(), Some("queued"));
        bed.release("1");
        let before = bed.count("others");

        // The owed run fails, and the run that confirms it stays open.
        bed.hold("3");
        if beside == Beside::Run {
            bed.hold("2");
        }
        let h = bed.start();
        if beside == Beside::Run {
            wait(|| bed.count("runs") == 2 && bed.count("others") > before);
            fs::write(bed.repo.root.join("z.txt"), "z").unwrap();
            wait(|| h.last().is_ok_and(|o| o.revision == 1));
            bed.release("2");
        }
        wait(|| bed.count("runs") == 3);
        assert_eq!(looks(&bed.repo), Some(true));
        (bed, h)
    }
    fn start(&self) -> Handle {
        self.pool.start(settings(&self.repo.root)).unwrap()
    }
    fn near(&self, name: &str) -> PathBuf {
        self.repo.root.with_file_name(name)
    }
    fn hold(&self, n: &str) {
        fs::write(self.near(&format!("hold{n}")), "").unwrap();
    }
    fn release(&self, n: &str) {
        fs::remove_file(self.near(&format!("hold{n}"))).unwrap();
    }
    fn count(&self, name: &str) -> usize {
        fs::read(self.near(name)).map_or(0, |b| b.len())
    }
    /// The stored `pending` of the file.
    fn mark(&self) -> Option<String> {
        let sql = "SELECT pending FROM test_file_keys WHERE path=?";
        self.repo
            .read(|tx| tx.query_row(sql, [self.x], |r| r.get(0)))
    }
    fn edit(&self, path: &str) {
        let path = self.repo.root.join(path);
        let comment = if path.extension().unwrap() == "py" {
            "#"
        } else {
            "//"
        };
        let text = fs::read_to_string(&path).unwrap();
        fs::write(path, format!("{text}{comment} edit\n")).unwrap();
    }
    /// Its failure is what the file says now.
    fn fails(&self, h: &Handle) -> bool {
        let files = h.status(true, end()).unwrap().detail.unwrap().files;
        let file = files.into_iter().find(|f| f.file.path == self.x);
        file.is_some_and(|f| f.current && f.known.is_some_and(|k| failed(&k)))
    }
}

fn the_owed_run_is_paid_by_its_failure(of: Of) {
    let mut wrong = vec![];
    for beside in [Beside::Run, Beside::Removal] {
        if beside == Beside::Run && matches!(of, Of::Vitest | Of::Jest) {
            continue;
        }
        let rows = owed_run(of, beside);
        if rows.iter().any(Option::is_some) {
            wrong.push((beside, rows));
        }
    }
    assert!(wrong.is_empty(), "{of:?}, during and after: {wrong:?}");
}

/// The mark of the file during its second run and after it.
fn owed_run(of: Of, beside: Beside) -> [Option<String>; 2] {
    let (bed, h) = Bed::new(of, beside);
    if beside == Beside::Removal {
        fs::remove_file(bed.repo.root.join(bed.y)).unwrap();
        let gone = "SELECT count(*)=1 FROM test_file_keys";
        wait(|| bed.repo.read(|tx| tx.query_row(gone, [], |r| r.get(0))));
    } else {
        bed.release("y");
        let saved = "SELECT count(*)>0 FROM known_states s JOIN checks c ON c.id=s.check_id
            WHERE c.test_path=? AND s.validity='current'";
        wait(|| (bed.repo).read(|tx| tx.query_row(saved, [bed.y], |r| r.get(0))));
    }
    let during = bed.mark();
    bed.release("3");
    wait(|| looks(&bed.repo) == Some(false) && !h.last().unwrap().running);
    let after = bed.mark();
    assert_eq!(bed.count("runs"), 3, "{of:?} {beside:?}");
    assert!(bed.fails(&h), "{of:?} {beside:?}");
    assert!(!h.retire(end()).unwrap().failed);
    [during, after]
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cut {
    Stop,
    /// Of the other file. It ends the second run of a runner without slots.
    Edit,
    /// Of the file itself, whose run at the new key says the same.
    OwnEdit,
}

/// The second run does not come to its end. The file gets another one, and is
/// not left queued.
fn an_interrupted_second_run_is_made_up_for(of: Of) {
    for cut in [Cut::Stop, Cut::Edit, Cut::OwnEdit] {
        let (bed, mut h) = Bed::new(of, Beside::Removal);
        match cut {
            Cut::Stop => {
                assert!(!h.retire(end()).unwrap().failed);
                // Nobody has confirmed the failure yet.
                assert_eq!(looks(&bed.repo), Some(true), "{of:?}");
                h = bed.start();
            }
            Cut::Edit => bed.edit(bed.y),
            Cut::OwnEdit => bed.edit(bed.x),
        }
        if cut != Cut::Stop {
            wait(|| h.last().is_ok_and(|o| o.ready && o.revision == 1));
        }
        bed.release("3");
        // After a cut it waits the 20 s of the background.
        crate::poll::until(Instant::now() + Duration::from_secs(60), 20, || {
            looks(&bed.repo) == Some(false) && !h.last().unwrap().running && bed.fails(&h)
        });
        assert_eq!(bed.mark(), None, "{of:?} {cut:?}");
        let least = if cut == Cut::Edit { 3 } else { 4 };
        assert!(bed.count("runs") >= least, "{of:?} {cut:?}");
        assert!(!h.retire(end()).unwrap().failed);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_owed_run_of_node_test_is_paid_by_its_failure() {
    the_owed_run_is_paid_by_its_failure(Of::Node);
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_interrupted_second_run_of_node_test_is_made_up_for() {
    an_interrupted_second_run_is_made_up_for(Of::Node);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_owed_run_of_vitest_is_paid_by_its_failure() {
    the_owed_run_is_paid_by_its_failure(Of::Vitest);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_interrupted_second_run_of_vitest_is_made_up_for() {
    an_interrupted_second_run_is_made_up_for(Of::Vitest);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_owed_run_of_jest_is_paid_by_its_failure() {
    the_owed_run_is_paid_by_its_failure(Of::Jest);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_interrupted_second_run_of_jest_is_made_up_for() {
    an_interrupted_second_run_is_made_up_for(Of::Jest);
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_owed_run_of_pytest_is_paid_by_its_failure() {
    the_owed_run_is_paid_by_its_failure(Of::Pytest);
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_interrupted_second_run_of_pytest_is_made_up_for() {
    an_interrupted_second_run_is_made_up_for(Of::Pytest);
}
