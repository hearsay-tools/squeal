//! 032-1041. A stop leaves a file `queued`, and the next daemon runs it. It
//! fails, so it runs once more by itself (`second.rs`), for which no claim
//! marks its row. No later publication may take that run for the owed one: its
//! end would leave the row `queued` for good.
use super::*;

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

/// Two test files. The second one passes.
fn repo(of: Of) -> (Repo, &'static str, &'static str) {
    let (x, y, pass, project) = match of {
        Of::Node => (
            "x.test.mjs",
            "y.test.mjs",
            "import test from 'node:test';test('works',()=>{});",
            r#""nodeTest":[{"name":"app","include":["*.test.mjs"]}],"#,
        ),
        Of::Vitest => (
            "x.test.mjs",
            "y.test.mjs",
            "import {test} from 'vitest';test('works',()=>{});",
            "",
        ),
        Of::Jest => (
            "x.test.js",
            "y.test.js",
            "test('works',()=>{});",
            r#""jest":[{"name":"app","config":"jest.config.js"}],"#,
        ),
        Of::Pytest => (
            "test_x.py",
            "test_y.py",
            pass(Pytest),
            r#""pytest":[{"name":"app","include":["test_*.py"],"python":".venv/bin/python"}],"#,
        ),
    };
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
                r#"{{{project}"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}},"lint":{{"enabled":false}}}}"#
            ),
        );
        write(x, &red(of, home.to_str().unwrap()));
        write(y, pass);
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

/// `pending` of each stored row, by its path.
fn rows(repo: &Repo) -> Vec<(String, Option<String>)> {
    repo.read(|tx| {
        tx.prepare("SELECT path,pending FROM test_file_keys ORDER BY path")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    })
}
/// Whether the second run is still to come, from its first failure on.
fn looks(repo: &Repo) -> Option<bool> {
    let sql = "SELECT max(value->>'pending') FROM json_each((SELECT value FROM meta WHERE key=?))";
    let key = format!("reruns:{}", id(&repo.root));
    repo.read(|tx| tx.query_row(sql, [key], |r| r.get(0)))
}

fn the_owed_run_is_paid_by_its_failure(of: Of) {
    let (repo, x, y) = repo(of);
    let home = repo.root.parent().unwrap().to_owned();
    let hold = |n: usize| home.join(format!("hold{n}"));
    let ran = || fs::read(home.join("runs")).map_or(0, |b| b.len());
    let queued = |path: &str| (path.to_owned(), Some("queued".to_owned()));
    let (pool, _) = single_slot(&repo);

    // The stop comes in the first run of the file.
    fs::write(hold(1), "").unwrap();
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| ran() == 1);
    assert!(!h.retire(end()).unwrap().failed);
    assert!(rows(&repo).contains(&queued(x)), "{:?}", rows(&repo));
    fs::remove_file(hold(1)).unwrap();

    // The owed run fails, and the run that confirms it stays open.
    fs::write(hold(3), "").unwrap();
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| ran() == 3);
    assert_eq!(looks(&repo), Some(true));
    // A publication for another reason, of which no run follows.
    fs::remove_file(repo.root.join(y)).unwrap();
    wait(|| rows(&repo).len() == 1);
    let during = rows(&repo);
    // Nothing comes after the end of that run.
    fs::remove_file(hold(3)).unwrap();
    wait(|| looks(&repo) == Some(false) && !h.last().unwrap().running);
    let after = rows(&repo);

    let known = current(&h, None);
    assert!(failed(&known), "{of:?}: {known:?}");
    assert_eq!(ran(), 3, "{of:?}");
    let settled = [(x.to_owned(), None::<String>)];
    assert_eq!(
        (&during[..], &after[..]),
        (&settled[..], &settled[..]),
        "{of:?}"
    );
    assert!(!h.retire(end()).unwrap().failed);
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
