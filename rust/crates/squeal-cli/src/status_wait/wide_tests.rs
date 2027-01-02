use super::super::own_proof::tests::{Seen, seen};
use super::*;

fn setup(current: bool, summary: &str) -> Setup {
    Setup {
        project: String::new(),
        path: "setup.mjs".into(),
        current,
        summary: summary.into(),
        all: vec![],
    }
}

/// As the status tells it, in the project of the named file or another one.
fn told(project: &str, validity: &str, summary: &str) -> Value {
    let check = object! {"kind"=>"setup","project"=>project,"testPath"=>"setup.mjs"};
    object! {"check"=>check,"validity"=>validity,"summary"=>summary}
}

/// Whether a look at a file that passes can be proved with these two.
fn agrees(setups: Vec<Setup>, failures: Vec<Value>) -> bool {
    let Seen {
        mut selected,
        mut status,
        ..
    } = seen(false);
    selected.wide.setups = setups;
    insert(&mut status, "knownFailures", failures);
    let said = selected.told_by(&status);
    let look = own_proof::Look {
        selected: &selected,
        status: &status,
    };
    assert_eq!(look.agrees(), said);
    said
}

/// The status is read before the selection, and a run can end between the two.
#[test]
fn a_setup_that_only_one_of_the_two_reads_has_is_read_again() {
    let (down, up) = (|| setup(true, "down"), || told("", "current", "down"));
    assert!(agrees(vec![], vec![]));
    assert!(agrees(vec![down()], vec![up()]));
    assert!(!agrees(vec![down()], vec![]));
    assert!(!agrees(vec![], vec![up()]));
    let other = told("", "current", "no service");
    assert!(!agrees(vec![down()], vec![other.clone()]));
    assert!(!agrees(vec![down()], vec![up(), other]));
}

#[test]
fn an_old_failure_of_a_setup_or_one_of_another_project_says_nothing() {
    assert!(agrees(vec![setup(false, "down")], vec![]));
    assert!(agrees(vec![], vec![told("", "stale", "down")]));
    assert!(agrees(vec![], vec![told("other", "current", "down")]));
}

#[test]
fn nothing_is_proved_while_packages_are_to_be_installed() {
    let mut s = seen(false);
    assert!(s.look().agrees());
    insert(&mut s.status, "awaitingInstall", true);
    assert!(!s.look().agrees());
}
