use super::super::decision_tests::current;
use super::*;
use squeal_store::repos::TestFileRef;

/// All that one look read and was told, and the answer about its files.
pub(in super::super) struct Seen {
    pub selected: Selection,
    pub status: Value,
    pub now: Value,
}

pub(super) fn row(project: &str, key: &str, fail: bool) -> Value {
    let known = object! {"fail"=>i64::from(fail)};
    object! {"project"=>project,"path"=>"x.test.mjs","key"=>key,"current"=>true,"known"=>known}
}

/// One named file with this verdict among 40. Another result landed meanwhile.
pub(in super::super) fn seen(fail: bool) -> Seen {
    let a = current(fail);
    let mut selected = Selection::of(a.selected.files);
    selected.rows = vec!["row".into()];
    selected.listed = 1;
    let flags = ["quiet", "conflict", "held", "problem", "unsatisfiable"];
    let mut now = object! {"ready"=>true,"revision"=>1i64,"fileCount"=>1i64};
    for flag in flags {
        insert(&mut now, flag, false);
    }
    insert(&mut now, "named", vec![row("", "new", fail)]);
    let mut status = a.status;
    insert(&mut status, "holds", Vec::<Value>::new());
    Seen {
        selected,
        status,
        now,
    }
}

impl Seen {
    pub fn look(&self) -> Look<'_> {
        Look {
            selected: &self.selected,
            status: &self.status,
        }
    }
}

/// Whether it is worth the question, and whether the answer proves it.
fn says(fail: bool, change: impl FnOnce(&mut Seen)) -> (bool, bool) {
    let mut s = seen(fail);
    change(&mut s);
    (s.look().agrees(), s.look().told(&s.now))
}

const PROVED: (bool, bool) = (true, true);

/// What is changed in a look, and how.
type Change = (&'static str, fn(&mut Seen));

#[test]
fn a_result_that_only_others_disturb_is_proved() {
    assert_eq!(says(false, |_| ()), PROVED);
    assert_eq!(says(true, |_| ()), PROVED);
}

#[test]
fn a_look_without_all_results_or_with_a_hold_is_not_worth_the_question() {
    let changes: [Change; 13] = [
        ("a hold", |s| {
            insert(&mut s.status, "holds", vec![object! {"cause"=>"merge"}]);
        }),
        ("a stored hold", |s| s.selected.holds[0] = Some("{}".into())),
        ("an edit on disk", |s| {
            s.selected.unseen = vec![unseen::Edit::of("m.mjs")];
        }),
        ("a name without a test", |s| {
            s.selected.unmatched = vec!["y".into()]
        }),
        ("a source without a test", |s| s.selected.hits.push(vec![])),
        ("a test that no runner lists", |s| {
            s.selected.not_run = vec!["y.test.mjs".into()]
        }),
        ("no row read", |s| s.selected.rows.clear()),
        ("pending", |s| s.selected.files[0].state = Validity::Pending),
        ("no verdict", |s| s.selected.files[0].verdict = None),
        ("no key", |s| s.selected.files[0].row.key = None),
        ("a told failure", |s| s.selected.files[0].told = true),
        ("nothing named", |s| s.selected.files.clear()),
        ("nothing named or read", |s| {
            s.selected.files.clear();
            s.selected.rows.clear();
        }),
    ];
    for (what, change) in changes {
        assert!(!says(false, change).0, "{what}");
    }
}

/// An edit that the named file does not read, before any of the steps (032-1396). Its
/// key is the same then.
#[test]
fn another_revision_or_number_of_files_is_no_other_result() {
    for fail in [false, true] {
        for what in ["revision", "fileCount"] {
            assert_eq!(says(fail, |s| insert(&mut s.now, what, 2i64)), PROVED);
        }
        assert_eq!(
            says(fail, |s| insert(&mut s.status, "revision", 2i64)),
            PROVED
        );
        // The row of a file keeps the revision of its last key.
        assert_eq!(says(fail, |s| s.selected.files[0].row.revision = 0), PROVED);
    }
}

#[test]
fn nothing_is_proved_while_the_daemon_is_not_sure_of_its_list() {
    let flags = ["quiet", "conflict", "held", "problem", "unsatisfiable"];
    for flag in flags {
        assert!(!says(false, |s| insert(&mut s.now, flag, true)).1, "{flag}");
    }
    assert!(!says(false, |s| insert(&mut s.now, "ready", false)).1);
}

/// It ended as red, and the status which is printed has no failure, or the reverse.
#[test]
fn a_status_with_another_verdict_is_read_again() {
    let none = |s: &mut Seen| insert(&mut s.status, "knownFailures", Vec::<Value>::new());
    assert!(!says(true, none).0);
    let red = current(true).status["knownFailures"].clone();
    assert!(
        !says(false, |s| insert(
            &mut s.status,
            "knownFailures",
            red.clone()
        ))
        .0
    );
    // An old failure of it, and one of another file, say nothing.
    let but = |key: &'static str, of: &'static str, v: &'static str| {
        let mut failure = list(&red)[0].clone();
        if of.is_empty() {
            insert(&mut failure, key, v);
        } else {
            let mut check = failure[of].clone();
            insert(&mut check, key, v);
            insert(&mut failure, of, check);
        }
        says(false, |s| {
            insert(&mut s.status, "knownFailures", vec![failure])
        })
    };
    assert_eq!(but("validity", "", "stale"), PROVED);
    assert_eq!(but("testPath", "check", "y.test.mjs"), PROVED);
    assert_eq!(but("project", "check", "other"), PROVED);
}

#[test]
fn another_answer_of_the_daemon_proves_nothing() {
    let changes: [Change; 7] = [
        ("another key", |s| {
            insert(&mut s.now, "named", vec![row("", "old", false)]);
        }),
        ("another verdict", |s| {
            insert(&mut s.now, "named", vec![row("", "new", true)]);
        }),
        ("not current", |s| {
            let mut row = row("", "new", false);
            insert(&mut row, "current", false);
            insert(&mut s.now, "named", vec![row]);
        }),
        ("another project", |s| {
            insert(&mut s.now, "named", vec![row("b", "new", false)]);
        }),
        ("none of it", |s| insert(&mut s.now, "named", Value::Null)),
        ("more than the source selects in the store", |s| {
            let other = object! {"project"=>"","path"=>"y.test.mjs","key"=>"k","current"=>true,"known"=>object!{}};
            insert(&mut s.now, "named", vec![row("", "new", false), other]);
        }),
        ("no such file", |s| {
            insert(&mut s.now, "named", Vec::<Value>::new());
        }),
    ];
    for (what, change) in changes {
        assert_eq!(says(false, change), (true, false), "{what}");
    }
    let passed = |s: &mut Seen| insert(&mut s.now, "named", vec![row("", "new", false)]);
    assert_eq!(says(true, passed), (true, false));
}

/// Two projects can list one file, and each has its own result for it.
#[test]
fn a_file_of_two_projects_needs_both() {
    let second = |s: &mut Seen| {
        let mut file = current(false).selected.files.remove(0);
        file.row.test_file = TestFileRef::new("b", "x.test.mjs");
        s.selected.files.push(file);
        s.selected.rows.push("row".into());
    };
    assert!(!says(false, second).1);
    let both = |b: Value| {
        move |s: &mut Seen| {
            second(s);
            insert(&mut s.now, "named", vec![row("", "new", false), b]);
        }
    };
    assert_eq!(says(false, both(row("b", "new", false))), PROVED);
    assert!(!says(false, both(row("b", "old", false))).1);
    assert!(!says(false, both(row("b", "new", true))).1);
    // The store knows one project and the daemon two.
    let more = |s: &mut Seen| {
        let rows = vec![row("", "new", false), row("b", "new", false)];
        insert(&mut s.now, "named", rows);
    };
    assert!(!says(false, more).1);
}

/// Which files a source or a folder selects is part of the answer (032-1396).
#[test]
fn a_file_of_a_source_or_a_folder_is_proved_as_a_named_one() {
    for fail in [false, true] {
        let by = |source, folder| {
            says(fail, |s| {
                let f = &mut s.selected.files[0];
                (f.named, f.source, f.folder) = (false, source, folder);
            })
        };
        assert_eq!(by(true, false), PROVED);
        assert_eq!(by(false, true), PROVED);
    }
}

/// The daemon has a whole list again when it answers, but the printed status has not.
#[test]
fn a_status_read_during_a_listing_counts_for_the_selected_files_alone() {
    let no_list = |s: &mut Seen| insert(&mut s.status, "testFilesListed", false);
    let in_part = |s: &mut Seen| insert(&mut s.status, "runnerPartPending", true);
    assert!(seen(false).look().listed());
    for change in [no_list as fn(&mut Seen), in_part] {
        let mut s = seen(false);
        change(&mut s);
        assert!(!s.look().listed());
        assert_eq!(says(false, change), PROVED);
        let failed = |s: &mut Seen| {
            change(s);
            s.selected.failed = true;
        };
        assert!(!says(false, failed).0);
    }
    assert_eq!(says(false, |s| s.selected.failed = true), PROVED);
}

/// The daemon did not say in this look which tests read the source. The answer does, so
/// the tests that the store knows of count if they are the same.
#[test]
fn a_source_without_its_answer_is_proved_by_the_last_one() {
    let source = |s: &mut Seen| s.selected.unanswered = vec!["m.mjs".into()];
    assert_eq!(says(false, source), PROVED);
    let more = |s: &mut Seen| {
        source(s);
        insert(
            &mut s.now,
            "named",
            vec![row("", "new", false), row("p", "new", false)],
        );
    };
    assert_eq!(says(false, more), (true, false));
}
