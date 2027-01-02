//! Edits during a look.
use super::*;

pub(super) fn edit(
    path: &'static str,
    text: &'static str,
) -> impl Fn(&Repo) + Send + Sync + 'static {
    move |r| fs::write(r.root.join(path), text).unwrap()
}

/// As `edit`, back once the store has the new key of this file.
pub(super) fn recorded(path: &str, text: &str, file: &str, r: &Repo) {
    let (old, _) = row(r, file);
    fs::write(r.root.join(path), text).unwrap();
    until("no new revision", || row(r, file).0 != old);
}

#[test]
fn an_edit_of_the_named_file_is_no_pass() {
    for at in STEPS {
        let told = wait(&with(PASS), (20_000, &[FILE]), at, edit(FILE, FAIL));
        told.again();
        told.ends(1, "fail");
    }
}

/// At each step of a look at these paths, which all pass, an edit makes one fail: that
/// is told, whether the daemon has heard of the edit by then or not. `heard` comes back
/// once the store has it.
pub(super) fn fails(
    r: impl Fn() -> Arc<Repo>,
    paths: &[&str],
    path: &'static str,
    text: &'static str,
    heard: impl Fn(&Repo) + Send + Sync + Copy + 'static,
) {
    let fails = |told: Told| {
        told.again();
        told.ends(1, "fail");
    };
    // The daemon compares the whole tree for its answer, so it sees this one before.
    // What comes after that answer has to be in the store.
    for at in [Step::Before, Step::Proof, Step::Asked] {
        fails(wait(&r(), (20_000, paths), at, edit(path, text)));
    }
    for at in STEPS {
        fails(wait(&r(), (20_000, paths), at, heard));
    }
}

/// As `fails`, of a test that read this.
fn no_pass(r: impl Fn() -> Arc<Repo>, path: &'static str, text: &'static str) {
    fails(r, &[FILE], path, text, move |r| {
        recorded(path, text, FILE, r)
    });
}

#[test]
fn an_edit_of_its_import_is_no_pass() {
    no_pass(|| with(PASS), "m.mjs", "export const n=2;\n");
}

#[test]
fn a_file_that_appears_for_its_import_is_no_pass() {
    const LATE: &str = "import test from 'node:test';
const late=await import('./late.mjs').then(()=>true,()=>false);
test('t',()=>{if(late)throw Error('late')});\n";
    no_pass(|| beside(&[], LATE), "late.mjs", "export {};\n");
}

#[test]
fn a_new_file_in_its_declared_folder_is_no_pass() {
    const CONFIG: &str = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],
        "inputs":{"x.test.mjs":["dir/**"]},"coverage":{"enabled":false}}"#;
    const LISTS: &str = "import test from 'node:test';import {readdirSync} from 'node:fs';
test('t',()=>{if(readdirSync('dir').length!==1)throw Error('another file')});\n";
    let files = [("squeal.config.json", CONFIG), ("dir/a", "a")];
    no_pass(|| beside(&files, LISTS), "dir/b", "b");
}

/// The daemon does not answer in time: an answer may take two rounds, which is a second. No
/// old pass, and once the others rest the failure is told without another question.
#[test]
fn an_edit_beside_an_unanswered_question_is_no_pass() {
    let event = |r: &Repo| {
        edit(FILE, FAIL)(r);
        sleep(Duration::from_millis(1200));
    };
    let told = wait(&with(PASS), (20_000, &[FILE]), Step::Asked, event);
    assert_eq!(told.own().len(), 1, "{}", told.why);
    told.again();
    told.ends(1, "fail");
}

const OTHER: &str = "other.mjs";
pub(super) const READER: &str = "y.test.mjs";

/// Beside another test, which alone reads `OTHER`.
fn with_other(test: &str) -> Arc<Repo> {
    let reads = "import test from 'node:test';import './other.mjs';test('y',()=>{});\n";
    beside(&[(OTHER, "export {};\n"), (READER, reads)], test)
}

/// Its key is the same after that, so the verdict needs no second look (032-1396).
#[test]
fn an_edit_that_it_does_not_read_is_no_reason_to_look_again() {
    for at in [Step::Before, Step::Proof, Step::Asked] {
        for (test, code, result) in [(PASS, 0, "pass"), (FAIL, 1, "fail")] {
            let event = |r: &Repo| recorded(OTHER, "export const o=1;\n", READER, r);
            let told = wait(&with_other(test), (20_000, &[FILE]), at, event);
            told.ends(code, result);
            assert_eq!(told.looks(), 1, "{}", told.why);
        }
    }
}

/// The daemon hears of it or finds it, and lists all files anew. The look waits for that.
#[test]
fn an_edit_elsewhere_that_is_just_heard_is_no_reason_to_look_again() {
    for at in [Step::Before, Step::Proof, Step::Asked] {
        let told = wait(&with_other(PASS), (20_000, &[FILE]), at, |r| {
            edit(OTHER, "export const o=1;\n")(r)
        });
        told.ends(0, "pass");
        assert_eq!(told.looks(), 1, "{}", told.why);
    }
}

/// Each look meets a new one.
#[test]
fn a_named_result_counts_while_others_are_edited() {
    for (test, code, result) in [(PASS, 0, "pass"), (FAIL, 1, "fail")] {
        let r = with_other(test);
        let (here, n) = (r.clone(), AtomicUsize::new(0));
        let relay = Relay::crowded(&r, move |step| {
            if step == Step::Proof {
                let n = n.fetch_add(1, Ordering::AcqRel);
                recorded(OTHER, &format!("export const o={n};\n"), READER, &here);
            }
            true
        });
        let (child, _) = spawn_via(&r, &relay, &["--wait=5000", FILE]);
        ended(child, &relay).ends(code, result);
    }
}
