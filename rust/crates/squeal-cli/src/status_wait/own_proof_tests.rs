use super::super::decision_tests::current;
use super::*;
use squeal_store::repos::TestFileRef;

/// All that one look read and was told, and the answer about its files.
struct Seen {
    observation: Value,
    selected: Selection,
    before: Value,
    status: Value,
    proof: Value,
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
    let count = |passed: i64| {
        object! {"revision"=>1i64,"total"=>1i64,"passed"=>passed,"failed"=>i64::from(fail),"pending"=>true}
    };
    let mut status = a.status;
    insert(&mut status, "holds", Vec::<Value>::new());
    Seen {
        observation,
        selected,
        before: count(1),
        status,
        proof: count(2),
        now,
    }
}

impl Seen {
    fn look(&self) -> Look<'_> {
        Look {
            observation: &self.observation,
            selected: &self.selected,
            before: &self.before,
            status: &self.status,
            proof: &self.proof,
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
fn a_look_in_which_anything_else_moved_is_not_worth_the_question() {
    let changes: [Change; 23] = [
        ("revision seen", |s| {
            insert(&mut s.observation, "revision", 2i64)
        }),
        ("revision before", |s| {
            insert(&mut s.before, "revision", 2i64)
        }),
        ("revision read", |s| insert(&mut s.status, "revision", 2i64)),
        ("revision after", |s| insert(&mut s.proof, "revision", 2i64)),
        ("revision of the row", |s| {
            s.selected.files[0].row.revision = 2
        }),
        ("a test more", |s| insert(&mut s.proof, "total", 2i64)),
        ("a test less seen", |s| {
            insert(&mut s.observation, "fileCount", 2i64)
        }),
        ("fewer results than read", |s| {
            insert(&mut s.proof, "passed", 0i64)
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
        ("by its folder", |s| s.selected.files[0].named = false),
        ("also by a source", |s| s.selected.files[0].source = true),
        ("also by a folder", |s| s.selected.files[0].folder = true),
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
    let changes: [Change; 8] = [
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
        ("no such file", |s| {
            insert(&mut s.now, "named", Vec::<Value>::new());
        }),
        ("another revision", |s| insert(&mut s.now, "revision", 2i64)),
        ("another test", |s| insert(&mut s.now, "fileCount", 2i64)),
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
        insert(&mut s.proof, "passed", 2i64);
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
    };
    // Nothing was compared for these two: another reader has its turn, or it lists.
    assert!(!look(&s, &Err(io::ErrorKind::WouldBlock.into())));
    let mut lists = s.now.clone();
    insert(&mut lists, "ready", false);
    assert!(!look(&s, &Ok(lists)));
    for _ in 0..3 {
        assert!(!look(&s, &Ok(s.now.clone())));
    }
    s.selected.rows = vec!["a new run".into()];
    assert!(look(&s, &Ok(yes.clone())));
    insert(&mut s.proof, "revision", 2i64);
    assert!(!look(&s, &Ok(yes)));
    assert_eq!(asked, 4);
}

/// All its comparisons together get half a second.
#[test]
fn a_slow_comparison_is_given_up_for_the_whole_wait() {
    let mut s = seen(false);
    let mut ask = Ask::new();
    let mut left = vec![];
    for n in 0..4 {
        s.selected.rows = vec![format!("run {n}")];
        assert!(!ask.proves(&s.look(), later(), |end| {
            let time = end.saturating_duration_since(Instant::now());
            left.push(time);
            std::thread::sleep(time.min(Duration::from_millis(300)));
            Err(io::ErrorKind::TimedOut.into())
        }));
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
