//! 032-613: somebody tries something in a linked folder while a run is open and
//! takes it back before the run ends, once and then again in the next run,
//! which the refusal of the first one starts.
use super::linked_modules::node_test;
use super::linked_saves::{During, RIGHT, Session, TEST};
use super::*;
use Outcome::{Pass, Unknown};

const BROKEN: &str = "export default 2;";

/// An edit in the app starts a run. In each of the next `runs`, the file has
/// another text (None: it is gone) from second `from` to second `to` of it.
fn tries(s: &mut Session, t: &Scratch, runs: usize, text: Option<&str>, from: f64, to: f64) {
    t.write("a.test.mjs", &format!("{TEST}//{}", s.now));
    let (first, end) = (s.runs.len(), s.now + 30.0);
    while s.runs.len() < first + runs {
        assert!(s.now < end, "{} runs, {} refused", s.runs.len(), s.refused);
        s.second(&mut |s, at| {
            let During(_, age) = at else { return };
            if age == from {
                match text {
                    Some(text) => s.save("late.js", text),
                    None => fs::remove_file(s.root.join("dep/late.js")).unwrap(),
                }
            }
            if age == to {
                s.save("late.js", RIGHT);
            }
        });
    }
}

fn started(t: &Scratch) -> Session {
    let mut s = Session::new(t, RIGHT, 5.0);
    s.save("late.js", RIGHT);
    s.until(Pass, 40.0);
    s
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn two_tries_in_two_runs_in_a_row_are_not_the_tests_own_writes() {
    let t = node_test("tries-two");
    let mut s = started(&t);
    tries(&mut s, &t, 2, Some(BROKEN), 1.0, 3.0);
    assert_eq!((s.refused, s.refused_other), (2, 0));
    s.until(Pass, 20.0);
    assert_eq!(s.runs.len(), 4);
    // One try is as good as two before.
    tries(&mut s, &t, 1, Some(BROKEN), 1.0, 3.0);
    assert_eq!((s.refused, s.refused_other), (3, 0));
    s.until(Pass, 20.0);
    s.e.shutdown().unwrap();
}

/// Two tries that no look sees count as the test's own. A run without any is
/// proof that it does not write there.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_run_that_leaves_the_folder_alone_ends_what_was_believed_of_the_test() {
    let t = node_test("tries-short");
    let mut s = started(&t);
    tries(&mut s, &t, 2, Some(BROKEN), 2.5, 2.5);
    assert_eq!((s.refused, s.runs.len()), (1, 3));
    s.until(Pass, 5.0);
    t.write("a.test.mjs", &format!("{TEST}//"));
    assert_eq!((s.quiet(20.0), s.refused), (1, 1));
    tries(&mut s, &t, 1, Some(BROKEN), 2.5, 2.5);
    assert_eq!(s.refused, 2);
    s.until(Pass, 20.0);
    s.e.shutdown().unwrap();
}

/// The tests build a file there for seconds, always with the same text. That
/// looks like somebody's tries, but the result comes as for a new text.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_slow_build_with_the_same_text_has_a_result_after_a_few_runs() {
    let t = node_test("tries-build");
    let mut s = started(&t);
    tries(&mut s, &t, 3, None, 1.0, 3.0);
    assert_eq!((s.refused, s.says()), (3, Some(Unknown)));
    assert!(s.why().contains("/dep/"), "{}", s.why());
    let began = s.now;
    while s.says() != Some(Pass) {
        s.second(&mut |s, at| match at {
            During(_, 1.0) => fs::remove_file(s.root.join("dep/late.js")).unwrap(),
            During(_, 3.0) => s.save("late.js", RIGHT),
            _ => (),
        });
        assert!(s.now < began + 200.0, "{}", s.why());
    }
    println!(
        "result after {} s, {} runs",
        s.now - began,
        s.runs.len() - 1
    );
    assert_eq!((s.runs.len(), s.refused_other), (7, 0));
    s.e.shutdown().unwrap();
}
