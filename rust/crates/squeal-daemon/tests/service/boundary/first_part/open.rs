//! 032-1076: an edit of a file that most tests load tells its own test before the
//! others are listed. The message says that those are open, in a pass above all:
//! nothing else in it does.
use super::*;

const OPEN: &str = " test files that recent edits affect are still to be checked.";

impl Repo {
    /// The test of `used.mjs`. Its first run with a content that has a file
    /// here stops the second host, so nothing after it is listed.
    fn own(&self) -> String {
        format!(
            "import {{readFileSync,unlinkSync}} from 'node:fs';import {{test}} from 'node:test';
import {{equal}} from 'node:assert';import used from './used.mjs';
try{{const f={:?}+used,pid=readFileSync(f,'utf8');unlinkSync(f);process.kill(+pid,'SIGSTOP')}}catch{{}}
test('own',()=>equal(String(used)[0],'1'));",
            self.beside("stops-")
        )
    }
}

fn context(r: &Repo) -> String {
    let mut told = None;
    wait_for(|| {
        told = match r.try_hook() {
            Ok(Reply::Answer {
                report: Some(report),
                answer: Answer::Context(text),
                ..
            }) => {
                vote(&r.f, &r.id, &tool(), report, true);
                Some(text.as_str().unwrap().to_owned())
            }
            _ => None,
        };
        told.is_some()
    });
    told.unwrap()
}
fn number(text: &str, before: &str) -> Option<usize> {
    let head = text.split_once(before)?.0;
    head.rsplit(' ').next()?.parse().ok()
}
#[test]
#[ignore = "requires paired Node executables"]
fn a_wide_edit_is_told_with_the_tests_that_are_still_open() {
    for (before, after, change) in [("1", "2", "PASS -> FAIL"), ("2", "1", "FAIL -> PASS")] {
        let r = Repo::with(&format!("import './used.mjs';{PASS}"), before);
        let fails = before == "2";
        r.run("used", &(r.own() + if fails { "// throw" } else { "" }));
        if fails {
            assert!(context(&r).contains("used.test.mjs"));
        }
        // A new failure runs once more by itself.
        wait_for(|| {
            let v = r.status();
            v["observation"]["running"].as_bool() == Some(false) && looked_again(&v)
        });
        r.silent();
        let pid = r.status()["hostPids"][1].as_i64().unwrap().to_string();
        fs::write(r.beside(&format!("stops-{after}")), pid).unwrap();
        let used = r.f.settings.root.join("used.mjs");
        fs::write(used, format!("export default {after};")).unwrap();
        let told = context(&r);
        assert!(told.contains("used.test.mjs"), "{told}");
        assert!(told.contains(change), "{told}");
        // One tier of the 201 that load the file has run.
        assert_eq!(number(&told, OPEN), Some(WIDE + 1 - 4), "{told}");
        assert!(told.contains(": at least "), "{told}");
        assert!(r.status()["observation"]["ready"].as_bool() == Some(false));
        r.silent();
        r.list();
        r.silent();
        // The whole listing says no less.
        let v = r.status();
        let squeal_json::Value::Array(files) = &v["files"] else {
            panic!("no files")
        };
        let open = files
            .iter()
            .filter(|f| f["phase"] == "queued" || f["phase"] == "running");
        assert_eq!(open.count(), WIDE + 1 - 4);
    }
}

/// The rest is listed after a start, and nobody edited what it loads.
#[test]
#[ignore = "requires paired Node executables"]
fn a_narrow_edit_says_nothing_of_the_tests_it_does_not_reach() {
    let mut r = Repo::new();
    r.restarted(FAIL);
    r.end_run();
    wait_for(|| r.ended("x", FAIL));
    let told = context(&r);
    assert!(told.contains("x.test.mjs"), "{told}");
    assert!(told.contains("not yet listed"), "{told}");
    assert!(!told.contains("still to be checked"), "{told}");
    r.list();
    r.silent();
}
