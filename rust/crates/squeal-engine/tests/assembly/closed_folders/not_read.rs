//! No run has read the name: a rule of `inputs`, a glob or the project itself
//! has it. What is in a closed folder is unknown, and not "no such file".
use super::*;

/// It forgives a missing file, and no other failure.
const WORD: &str = "import test from 'node:test';import fs from 'node:fs';test('works',()=>{
let t='';try{t=fs.readFileSync('late/x','utf8')}catch(e){if(e.code!=='ENOENT')throw e}
if(t==='bad')throw Error(t)});";
const PASS: Option<bool> = Some(true);
const FAIL: Option<bool> = Some(false);

impl Bed {
    /// `late/` is open and empty.
    fn late(there: bool, prepare: impl FnOnce(&Scratch)) -> Self {
        let t = Scratch::new("closed");
        fs::create_dir(t.0.join("repo/late")).unwrap();
        prepare(&t);
        git(&t, &["add", "-A"]);
        let shut = Shut(t.0.join("repo/late"));
        Self::start(t, shut, there.then_some("node-test"))
    }
    /// What counts for each file: whether it passed.
    fn ends(&mut self) -> Vec<Option<bool>> {
        self.rests();
        self.now()
    }
    fn now(&self) -> Vec<Option<bool>> {
        let mut files = self.e.status().files;
        files.sort_by(|a, b| a.file.path.cmp(&b.file.path));
        let ends = files.iter().map(|f| {
            let known = f.known.as_ref().filter(|_| f.current)?;
            Some(known.states[0].outcome == Outcome::Pass)
        });
        ends.collect()
    }
}

/// `b`, `c` and `d` have it by its name and by two globs, `a` and `e` do not.
fn a_rule_has_not_what_is_in_a_closed_folder(there: bool) {
    let mut bed = Bed::late(there, |t| {
        t.write(
            "squeal.config.json",
            r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"inputs":{"b.test.mjs":["late/x"],"c.test.mjs":["late/**"],"d.test.mjs":["**/x"],"e.test.mjs":["later/**","!late/**"]},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
        );
        for name in ["b", "c", "d"] {
            t.write(&format!("{name}.test.mjs"), WORD);
        }
        t.write(
            "e.test.mjs",
            "import test from 'node:test';test('e',()=>{})",
        );
    });
    let all = |is| [PASS, is, is, is, PASS];
    assert_eq!(bed.ends(), all(PASS), "{:?}", bed.e.status());
    let empty = bed.e.status().files;
    // Empty, and no file tells that it closes.
    bed.shut.mode(0);
    assert_eq!(bed.ends(), all(None), "{:?}", bed.e.status());
    bed.shut.mode(0o755);
    assert_eq!(bed.ends(), all(PASS), "{:?}", bed.e.status());

    bed.t.write("late/x", "bad");
    assert_eq!(bed.ends(), all(FAIL), "{:?}", bed.e.status());
    // Without the file the keys would be those of the empty folder.
    bed.shut.mode(0);
    assert_eq!(bed.ends(), all(None), "{:?}", bed.e.status());
    bed.shut.mode(0o755);
    assert_eq!(bed.ends(), all(FAIL), "{:?}", bed.e.status());
    for i in [0, 4] {
        assert_eq!(bed.e.status().files[i].key, empty[i].key);
    }
    bed.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_rule_has_not_what_is_in_a_closed_folder_here() {
    a_rule_has_not_what_is_in_a_closed_folder(false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_rule_has_not_what_is_in_a_closed_folder_there() {
    a_rule_has_not_what_is_in_a_closed_folder(true);
}

/// Vite leaves out of a glob what it cannot list, and says nothing.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_glob_goes_into_a_closed_folder() {
    let t = Scratch::new("closed");
    project(&t, "", &["parts/one.mjs"], &[], "");
    fs::create_dir(t.0.join("repo/parts/in")).unwrap();
    t.write("parts/one.mjs", "export default 1;");
    t.write("parts/in/two.mjs", "export default 2;");
    let body = "const n=Object.keys(import.meta.glob('./parts/**/*.mjs',{eager:true})).length;\
                fs.appendFileSync('../seen',n+'\\n');if(n>1)throw Error('two');";
    spec(&t, "b.test.mjs", body);
    git(&t, &["add", "a.test.mjs", "b.test.mjs"]);
    let shut = Shut::new(&t, "parts/in");
    let mut bed = Bed::start(t, shut, None);
    assert_eq!(bed.ends(), [PASS, None], "{:?}", bed.e.status());
    bed.shut.mode(0o755);
    assert_eq!(bed.ends(), [PASS, FAIL], "{:?}", bed.e.status());
    bed.shut.mode(0);
    assert_eq!(bed.ends(), [PASS, None], "{:?}", bed.e.status());
    bed.e.shutdown().unwrap();
}

/// `b` fails once `word` is there.
fn of_the_project(config: &str) -> Scratch {
    let t = Scratch::new("closed");
    project(&t, "", &[], &[], "");
    fs::create_dir(t.0.join("repo/late")).unwrap();
    t.write("vitest.config.mjs", config);
    let body = "if(process.env.WORD||import.meta.env.VITE_WORD)throw Error('word')";
    spec(&t, "b.test.mjs", body);
    git(&t, &["add", "-A"]);
    t
}

/// The setup of the project imports a module there, and does without it. Every
/// test has the module in its key, also as one that is not there.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_project_imports_from_a_closed_folder_in_its_setup() {
    let t = of_the_project(
        "export default {test:{cache:false,include:['*.test.mjs'],globalSetup:['./setup.mjs']}};",
    );
    t.write(
        "setup.mjs",
        "export default async()=>{try{process.env.WORD=(await import('./late/x.mjs')).default}catch{}}",
    );
    let shut = Shut(t.0.join("repo/late"));
    let mut bed = Bed::start(t, shut, None);
    assert_eq!(bed.ends(), [PASS, PASS], "{:?}", bed.e.status());
    bed.t.write("late/x.mjs", "export default 'bad';");
    assert_eq!(bed.ends(), [PASS, FAIL], "{:?}", bed.e.status());
    bed.shut.mode(0);
    assert_eq!(bed.ends(), [None, None], "{:?}", bed.e.status());
    bed.shut.mode(0o755);
    assert_eq!(bed.ends(), [PASS, FAIL], "{:?}", bed.e.status());
    bed.e.shutdown().unwrap();
}

/// The runner host looks for env files and ends at a closed folder. It says so,
/// and nothing that it found before counts.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_project_has_its_env_file_in_a_closed_folder() {
    let t =
        of_the_project("export default {envDir:'late',test:{cache:false,include:['*.test.mjs']}};");
    let shut = Shut(t.0.join("repo/late"));
    let mut bed = Bed::start(t, shut, None);
    assert_eq!(bed.ends(), [PASS, PASS], "{:?}", bed.e.status());
    bed.t.write("late/.env", "VITE_WORD=bad\n");
    assert_eq!(bed.ends(), [PASS, FAIL], "{:?}", bed.e.status());
    bed.shut.mode(0);
    until_in(30, || {
        bed.pump();
        bed.e.status().problem.is_some()
    });
    let s = bed.e.status();
    assert!(s.problem.unwrap().contains("EACCES"));
    assert!(s.files.iter().all(|f| !f.current));
    bed.shut.mode(0o755);
    until_in(30, || {
        bed.pump();
        bed.e.status().ready && bed.now() == [PASS, FAIL]
    });
    bed.e.shutdown().unwrap();
}
