//! 032-910. A test that lists the checkout itself, in one command with a test
//! that makes and removes entries there.
use super::*;
use root_entries::{Act, ENTRIES, IGNORED};
use squeal_ci::{codec::read_bundle, select};
use squeal_json::parse;

#[path = "../../../../squeal-engine/tests/assembly/root_entries.rs"]
mod root_entries;

const LISTS: &str = "import { test } from 'vitest'; import fs from 'node:fs';
const wait = () => new Promise((r) => setTimeout(r, 30));
test('lists', async () => { for (let i = 0; i < 20; i++) { fs.readdirSync('.'); await wait(); } });";

fn vitest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest")
}

fn alone(name: &str) -> bool {
    if std::env::var_os("SQUEAL_TEST_RECORD_SUBPROCESS").is_some() {
        return true;
    }
    if !vitest().exists() {
        eprintln!("requires pnpm install");
        return false;
    }
    let run = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("ci::record::tops::{name}")])
        .arg("--nocapture")
        .env("CI", "true")
        .env("SQUEAL_TEST_SETTLED_MS", "-Infinity")
        .env("SQUEAL_TEST_RECORD_SUBPROCESS", "yes")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{text}");
    assert!(String::from_utf8_lossy(&run.stdout).contains("1 passed"));
    false
}

struct Job {
    _tmp: tempfile::TempDir,
    root: PathBuf,
}
impl Job {
    /// `makes`: what the other test does twice, in the checkout itself.
    fn new(makes: &str) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let cwd = tmp.path().canonicalize().unwrap();
        let root = cwd.join("job");
        fs::create_dir(&root).unwrap();
        let put = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
        put("package.json", r#"{"private":true,"type":"module"}"#);
        put(".gitignore", &format!("{IGNORED}/out\nnode_modules\n"));
        put("kept", "");
        fs::create_dir(root.join("src")).unwrap();
        put("src/x", "");
        put("lists.test.mjs", LISTS);
        put(
            "makes.test.mjs",
            &format!(
                "import {{ test }} from 'vitest'; import fs from 'node:fs';
const wait = () => new Promise((r) => setTimeout(r, 100));
test('makes', async () => {{ for (let i = 0; i < 2; i++) {{ {makes} }} }});"
            ),
        );
        git(&root, &["init", "-q"]);
        git(&root, &["add", "."]);
        git(&root, &["commit", "-qm", "fixture"]);
        // What a checkout has before its tests, and a commit has not.
        fs::create_dir(root.join("out")).unwrap();
        fs::create_dir(root.join("tmp-stands")).unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        let link = std::os::unix::fs::symlink::<PathBuf, PathBuf>;
        link(
            vitest().canonicalize().unwrap(),
            root.join("node_modules/vitest"),
        )
        .unwrap();
        Self { _tmp: tmp, root }
    }

    /// The files that the export holds, and what it says of the others.
    fn exported(&self) -> (Vec<String>, String) {
        let bin = std::env::current_exe().unwrap();
        let exe = script(
            self.root.parent().unwrap(),
            &format!(
                "\"{}\" --exact ci::record::endpoint_entry --nocapture --quiet | sed -n '/^{{/p'",
                bin.display()
            ),
        );
        let runner = vitest().join("vitest.mjs");
        let run = ["node", runner.to_str().unwrap(), "run", "--maxWorkers=2"];
        let mut command = args(&["--shard=1/1", "--out", "../parts", "--"]);
        command.extend(args(&run));
        let (code, _, err) = run_with_exe(&command, &self.root, &exe);
        assert_eq!(code, 0, "{err}");
        let command = args(&["--parts", "../parts", "--out", "../out.gz"]);
        let (code, _, err) = export::run_cli(&command, &self.root);
        if err.contains("no test file to export") {
            return (vec![], err);
        }
        assert_eq!(code, 0, "{err}");
        let bundle = read_bundle(&fs::read(self.root.join("../out.gz")).unwrap()).unwrap();
        let files = bundle["testFiles"].as_array().unwrap().iter();
        let paths = files.map(|f| f["path"].as_str().unwrap().to_owned());
        (paths.collect(), err)
    }

    /// What `ci select` finds that need not run.
    fn kept(&self) -> Vec<String> {
        let command = args(&["--export", "../out.gz", "--out", "../plan.json"]);
        let (code, _, err) = select::run_cli(&command, &self.root);
        assert_eq!(code, 0, "{err}");
        let plan = parse(&fs::read_to_string(self.root.join("../plan.json")).unwrap()).unwrap();
        let kept = plan["projects"][0]["kept"].as_array().unwrap().iter();
        kept.map(|f| f.as_str().unwrap().to_owned()).collect()
    }

    fn commit(&self, name: &str) {
        fs::write(self.root.join(name), "").unwrap();
        git(&self.root, &["add", "-f", name]);
        git(&self.root, &["commit", "-qm", "one more"]);
    }
}

#[test]
fn names_that_git_ignores_leave_the_result_in_the_export() {
    if !alone("names_that_git_ignores_leave_the_result_in_the_export") {
        return;
    }
    let made = "fs.mkdirSync('tmp-1'); fs.writeFileSync('tmp-1/x', ''); \
                const d = fs.mkdtempSync('tmp-2'); await wait(); \
                fs.rmSync('tmp-1', { recursive: true }); fs.rmdirSync(d);";
    let job = Job::new(made);
    let (files, err) = job.exported();
    assert_eq!(files, ["lists.test.mjs", "makes.test.mjs"], "{err}");
    assert_eq!(job.kept(), ["lists.test.mjs", "makes.test.mjs"]);
    job.commit("more.txt");
    assert_eq!(job.kept(), ["makes.test.mjs"]);
}

#[test]
fn an_entry_that_git_does_not_ignore_leaves_it_out() {
    if !alone("an_entry_that_git_does_not_ignore_leaves_it_out") {
        return;
    }
    let mut wrong = vec![];
    // `extra` would be no input of the commit in any case.
    for (name, act, want) in ENTRIES.into_iter().filter(|e| e.0 != "extra") {
        let made = match act {
            Act::File => {
                format!("fs.writeFileSync('{name}', ''); await wait(); fs.rmSync('{name}');")
            }
            Act::Folder => format!("fs.mkdirSync('{name}'); await wait(); fs.rmdirSync('{name}');"),
            Act::Away => format!(
                "fs.renameSync('{name}', '../aside'); await wait(); fs.renameSync('../aside', '{name}');"
            ),
        };
        let (files, err) = Job::new(&made).exported();
        // A test that moves a tracked entry changed its own input (032-1424).
        let moved = matches!(act, Act::Away) && name != "tmp-stands";
        let has = |file: &str| files.iter().any(|f| f == file);
        assert_eq!(has("makes.test.mjs"), !moved, "{name}: {err}");
        let kept = has("lists.test.mjs");
        assert_eq!(
            !kept,
            err.contains("other content, or none, for ./"),
            "{err}"
        );
        if kept != want {
            wrong.push((name, act, want));
        }
    }
    // Git cannot be asked for the folder where a link is now.
    let linked = "fs.rmSync('tmp-1', { force: true }); fs.mkdirSync('tmp-1'); await wait(); \
                  fs.rmdirSync('tmp-1'); fs.symlinkSync('src', 'tmp-1');";
    assert_eq!(Job::new(linked).exported().0, ["makes.test.mjs"]);
    assert!(wrong.is_empty(), "(name, act, wanted): {wrong:?}");
}
