use super::super::decision_tests::current;
use super::*;
use squeal_store::repos::TestFileRef;

/// All that one look read and was told, and the answer about its files.
struct Seen {
    observation: Value,
    selected: Selection,
    status: Value,
    now: Value,
}

fn row(project: &str, key: &str, fail: bool) -> Value {
    let known = object! {"fail"=>i64::from(fail)};
    object! {"project"=>project,"path"=>"x.test.mjs","key"=>key,"current"=>true,"known"=>known}
}

/// One named file with this verdict among 40. Another result landed meanwhile.
fn seen(fail: bool) -> Seen {
    let a = current(fail);
    let mut selected = Selection::of(a.selected.files);
    selected.rows = vec!["row".into()];
    selected.listed = 1;
    let flags = ["quiet", "conflict", "held", "problem", "unsatisfiable"];
    let mut observation = object! {"ready"=>true,"revision"=>1i64,"fileCount"=>1i64};
    for flag in flags {
        insert(&mut observation, flag, false);
    }
    let mut now = observation.clone();
    insert(&mut now, "named", vec![row("", "new", fail)]);
    let mut status = a.status;
    insert(&mut status, "holds", Vec::<Value>::new());
    Seen {
        observation,
        selected,
        status,
        now,
    }
}

impl Seen {
    fn look(&self) -> Look<'_> {
        Look {
            observation: &self.observation,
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
    let changes: [Change; 16] = [
        ("no list", |s| {
            insert(&mut s.status, "testFilesListed", false)
        }),
        ("a runner without its list", |s| {
            insert(&mut s.status, "runnerPartPending", true)
        }),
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
        ("a source", |s| s.selected.unanswered = vec!["m.mjs".into()]),
        ("a test that no runner lists", |s| {
            s.selected.not_run = vec!["y.test.mjs".into()]
        }),
        ("one that waits for its moment", |s| {
            s.selected.files[0].live = Some(phases::Phase::Awaits)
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
            assert_eq!(
                says(fail, |s| insert(&mut s.observation, what, 0i64)),
                PROVED
            );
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
        assert!(!says(false, |s| insert(&mut s.observation, flag, true)).0);
        assert!(!says(false, |s| insert(&mut s.now, flag, true)).1, "{flag}");
    }
    assert!(!says(false, |s| insert(&mut s.observation, "ready", false)).0);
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

fn later() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

/// The same rows, of which the daemon said no, are not worth a second comparison.
#[test]
fn a_wait_asks_once_for_the_same_rows() {
    let mut s = seen(false);
    let (mut ask, mut asked) = (Ask::new(), 0);
    let yes = s.now.clone();
    insert(&mut s.now, "named", vec![row("", "old", false)]);
    let mut look = |s: &Seen, answer: &io::Result<Value>| {
        ask.proves(&s.look(), later(), |_| {
            asked += 1;
            match answer {
                Ok(v) => Ok(v.clone()),
                Err(e) => Err(e.kind().into()),
            }
        })
        .is_some()
    };
    // Nothing was compared for these two: another reader has its turn, or it lists.
    assert!(!look(&s, &Err(io::ErrorKind::WouldBlock.into())));
    let mut lists = s.now.clone();
    insert(&mut lists, "ready", false);
    assert!(!look(&s, &Ok(lists)));
    // Nor does it know every test of a source all the time.
    let mut unknown = s.now.clone();
    insert(&mut unknown, "named", Value::Null);
    assert!(!look(&s, &Ok(unknown)));
    for _ in 0..3 {
        assert!(!look(&s, &Ok(s.now.clone())));
    }
    // The same rows once more, when an edit was taken back.
    insert(&mut s.status, "revision", 3i64);
    assert!(!look(&s, &Ok(s.now.clone())));
    s.selected.rows = vec!["a new run".into()];
    assert!(look(&s, &Ok(yes)));
    assert_eq!(asked, 6);
}

/// All its comparisons together get half a second.
#[test]
fn a_slow_comparison_is_given_up_for_the_whole_wait() {
    let mut s = seen(false);
    let mut ask = Ask::new();
    let mut left = vec![];
    for n in 0..4 {
        s.selected.rows = vec![format!("run {n}")];
        assert!(
            !ask.proves(&s.look(), later(), |end| {
                let time = end.saturating_duration_since(Instant::now());
                left.push(time);
                std::thread::sleep(time.min(Duration::from_millis(300)));
                Err(io::ErrorKind::TimedOut.into())
            })
            .is_some()
        );
    }
    assert_eq!(left.len(), 2, "{left:?}");
    assert!(
        left[0] <= MOST_TIME && left[1] <= Duration::from_millis(200),
        "{left:?}"
    );
}

#[test]
fn a_question_near_the_deadline_leaves_time_for_one_more_look() {
    let by = Instant::now() + Duration::from_millis(200);
    let mut at = by;
    Ask::new().proves(&seen(false).look(), by, |end| {
        at = end;
        Err(io::ErrorKind::TimedOut.into())
    });
    assert!(by - at >= Duration::from_millis(95), "{:?}", by - at);
}
