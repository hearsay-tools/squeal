//! 032-1041. A stop leaves a file `queued`, and the next daemon runs it. It
//! fails, so it runs once more by itself (`second.rs`), for which no claim
//! marks its row. No later publication may take that run for the owed one: its
//! end would leave the row `queued` for good.
use super::*;
use squeal_scheduler::capacity::Capacity;
use std::time::Duration;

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

fn jest(home: &Path) -> PathBuf {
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
    /// The run of another file ends, and nothing comes after it. The background
    /// of Vitest and of Jest has one run at a time.
    Run,
    /// Another file goes. No run follows.
    Removal,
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
    let (repo, x, y) = repo(of, beside);
    let home = repo.root.parent().unwrap().to_owned();
    let hold = |n: &str| home.join(format!("hold{n}"));
    let count = |name: &str| fs::read(home.join(name)).map_or(0, |b| b.len());
    let mark = |path: &str| -> Option<String> {
        let sql = "SELECT pending FROM test_file_keys WHERE path=?";
        repo.read(|tx| tx.query_row(sql, [path], |r| r.get(0)))
    };
    let pool = slots(&repo);

    // The stop comes in the first run of the file.
    fs::write(hold("1"), "").unwrap();
    if beside == Beside::Run {
        fs::write(hold("y"), "").unwrap();
    }
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| count("runs") == 1);
    assert!(!h.retire(end()).unwrap().failed);
    assert_eq!(mark(x).as_deref(), Some("queued"));
    fs::remove_file(hold("1")).unwrap();
    let before = count("others");

    // The owed run fails, and the run that confirms it stays open.
    fs::write(hold("3"), "").unwrap();
    let h = pool.start(settings(&repo.root)).unwrap();
    let slots = beside == Beside::Run;
    wait(|| count("runs") == 3 && (!slots || count("others") > before));
    assert_eq!(looks(&repo), Some(true));
    if beside == Beside::Removal {
        fs::remove_file(repo.root.join(y)).unwrap();
        let gone = "SELECT count(*)=1 FROM test_file_keys";
        wait(|| repo.read(|tx| tx.query_row(gone, [], |r| r.get(0))));
    } else {
        fs::remove_file(hold("y")).unwrap();
        let saved = "SELECT count(*)>0 FROM known_states s JOIN checks c ON c.id=s.check_id
            WHERE c.test_path=? AND s.validity='current'";
        wait(|| repo.read(|tx| tx.query_row(saved, [y], |r| r.get(0))));
    }
    let during = mark(x);
    fs::remove_file(hold("3")).unwrap();
    wait(|| looks(&repo) == Some(false) && !h.last().unwrap().running);
    let after = mark(x);

    assert_eq!(count("runs"), 3, "{of:?} {beside:?}");
    let files = h.status(true, end()).unwrap().detail.unwrap().files;
    let file = files.into_iter().find(|f| f.file.path == x).unwrap();
    assert!(file.current && failed(&file.known.unwrap()), "{of:?}");
    assert!(!h.retire(end()).unwrap().failed);
    [during, after]
}

/// Room for both runs beside each other.
fn slots(repo: &Repo) -> Owners {
    Owners::new(
        repo.scratch.clone(),
        repo.writer.clone(),
        Capacity::new(4.try_into().unwrap(), 2.try_into().unwrap()),
        temp(repo),
        Duration::from_secs(30),
    )
    .unwrap()
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_owed_run_of_node_test_is_paid_by_its_failure() {
    the_owed_run_is_paid_by_its_failure(Of::Node);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_owed_run_of_vitest_is_paid_by_its_failure() {
    the_owed_run_is_paid_by_its_failure(Of::Vitest);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_owed_run_of_jest_is_paid_by_its_failure() {
    the_owed_run_is_paid_by_its_failure(Of::Jest);
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_owed_run_of_pytest_is_paid_by_its_failure() {
    the_owed_run_is_paid_by_its_failure(Of::Pytest);
}
