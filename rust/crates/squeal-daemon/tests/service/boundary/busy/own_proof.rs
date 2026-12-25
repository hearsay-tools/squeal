//! 032-607: a saved fix while the engine gives no answer at all. The hook
//! proves it by itself: the inputs on disk are those of the recorded key.
use super::*;
use crate::hook_read::{AFTER_UNANSWERED, BEFORE_LOOK, LISTED};
use squeal_engine::revision::{Disk, Source};

#[path = "after_edit.rs"]
mod after_edit;

const FIXED: &str = "import './lib/dep.mjs';import test from 'node:test';test('works',()=>{});";
const DEP: &str = "export default 1;";
/// What the first step of an edit stores beside the rows of the changed files.
const WITHDRAWN: &str = "UPDATE test_file_keys SET key=NULL;
    UPDATE known_states SET validity='stale' WHERE validity='current';";
const OTHER: &str = "UPDATE known_states SET observed_at=observed_at+1
    WHERE check_id IN (SELECT id FROM checks WHERE test_path='y.test.mjs');";

/// As Vitest does for the snapshot of each test file, and for the files of its
/// configuration. This repository has none of them.
const ABSENT: &str = "UPDATE test_files SET closure_paths=json_insert(closure_paths,'$[#]',
    '__snapshots__/x.test.mjs.snap') WHERE path='x.test.mjs';
    UPDATE environment_walks SET files='[\"vitest.config.ts\"]';";
const LISTS: &str = "UPDATE test_files SET closure_paths=json_insert(closure_paths,'$[#]','lib/')
    WHERE path='x.test.mjs';";

struct Bed {
    f: Fixture,
    id: String,
    busy: PathBuf,
}

/// The failure of `x` is told and its fix is saved. Then the engine is held.
fn bed() -> Bed {
    bed_of(true)
}

/// Or the failure of `x` is saved and no hook has told it.
fn bed_of(told: bool) -> Bed {
    let (f, id) = live_with(|s| {
        s.git = s.root.parent().unwrap().join("git");
        fs::write(&s.git, GIT).unwrap();
        fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
        fs::create_dir(s.root.join("lib")).unwrap();
        fs::write(s.root.join("lib/dep.mjs"), DEP).unwrap();
        fs::write(s.root.join("y.test.mjs"), PASS).unwrap();
    });
    let busy = PathBuf::from(format!("{}.busy", f.settings.git.display()));
    for session in ["s", "t"] {
        let start = Origin::Start {
            source: Some("startup".into()),
        };
        disposition_in(&f, Harness::ClaudeCode, (session, "main"), start).unwrap();
        batch_in(&f, &id, session, false).0.expect("the start");
    }
    let other = Request::Run {
        root: f.settings.root.clone(),
        registration: id.clone(),
        files: vec![TestFileRef::new("app", "y.test.mjs")],
        promote_ms: 5000,
    };
    f.service.dispatch(other, end()).unwrap();
    if told {
        run(&f, &id, FAIL);
        for session in ["s", "t"] {
            let text = batch_in(&f, &id, session, false).0.expect("the failure");
            assert!(text.contains("PASS -> FAIL"), "{text}");
        }
        run(&f, &id, FIXED);
    } else {
        run(&f, &id, FAIL);
    }
    fs::write(&busy, "").unwrap();
    logged();
    write(&f.service.writers[0], ABSENT);
    Bed { f, id, busy }
}

impl Bed {
    fn store(&self, sql: &'static str) {
        write(&self.f.service.writers[0], sql);
    }
    /// The hook has the fix, does not tell it, and the log says why.
    fn withheld(&self, why: &str) {
        assert_eq!(batch(&self.f, &self.id).0, None);
        let line = logged().pop().expect("a line");
        assert!(line.contains(why), "{why}: {line}");
    }
    /// As the engine stores an edit, and `sql` with it.
    fn recorded_as_on_disk<const N: usize>(&self, names: [&'static str; N], sql: &'static str) {
        let format = squeal_keys::files::ObjectFormat::Sha1;
        let mut disk = Disk::new(&self.f.settings.root, format, || 0).unwrap();
        let stats = names.map(|n| (n, disk.stat(n.as_bytes()).unwrap().unwrap()));
        let job = Job::new("engine", Priority::Edit, move |tx| {
            for (name, s) in &stats {
                let row =
                    "UPDATE file_hashes SET mtime_ms=?,ctime_ms=?,size=?,inode=? WHERE path=?";
                let (size, inode) = (s.size as i64, s.inode as i64);
                tx.execute(
                    row,
                    rusqlite::params![s.mtime_ms, s.ctime_ms, size, inode, name],
                )?;
            }
            tx.execute_batch(sql)
        });
        let done = self.f.service.writers[0].submit(job).unwrap();
        let done = done.wait_until(end());
        assert!(matches!(done, writer::Completion::Committed(())));
    }
    fn free(&self) {
        fs::remove_file(&self.busy).unwrap();
    }
}

/// Also when another run ends during each hook.
#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_of_the_last_edit_is_told_while_the_engine_stays_busy() {
    let b = bed();
    let told: Vec<_> = (0..3)
        .map(|_| {
            b.store(OTHER);
            let writer = b.f.service.writers[0].clone();
            BEFORE_LOOK.set(Some(Box::new(move || write(&writer, OTHER))));
            batch(&b.f, &b.id).0
        })
        .collect();
    let text = told[0].as_deref().expect("the fix");
    assert!(
        text.contains("FAIL -> PASS") && !text.contains(UNSURE),
        "{text}"
    );
    assert_eq!(told[1..], [None, None]);
    let looked = BEFORE_LOOK.take().is_none();
    assert!(!looked, "a look without a fix to tell");
    b.free();
    assert_eq!(batch(&b.f, &b.id).0, None);
}

/// The engine has not read any of these changes.
#[test]
#[ignore = "requires paired Node executables"]
fn a_changed_input_withholds_the_fix() {
    let b = bed();
    let root = &b.f.settings.root;
    let (test, dep, moved) = ("x.test.mjs", root.join("lib/dep.mjs"), root.join("moved"));
    let same_as_before = |change: &dyn Fn()| {
        // Two writes in one tick of the file system's clock look like one.
        thread::sleep(Duration::from_millis(20));
        change();
        b.withheld("an input changed on the disk");
        let _ = fs::remove_dir(&dep);
        fs::write(root.join(test), FIXED).unwrap();
        fs::write(&dep, DEP).unwrap();
        b.recorded_as_on_disk([test, "lib/dep.mjs"], "");
    };
    same_as_before(&|| fs::write(root.join(test), FAIL).unwrap());
    same_as_before(&|| fs::write(&dep, "export default 2;").unwrap());
    // The same content with a new time: the engine may have to read it again.
    same_as_before(&|| fs::write(&dep, DEP).unwrap());
    same_as_before(&|| fs::remove_file(&dep).unwrap());
    same_as_before(&|| {
        fs::remove_file(&dep).unwrap();
        fs::create_dir(&dep).unwrap();
    });
    same_as_before(&|| {
        fs::rename(&dep, &moved).unwrap();
        std::os::unix::fs::symlink(&moved, &dep).unwrap();
    });
    let text = batch(&b.f, &b.id).0.expect("the fix");
    assert!(text.contains("FAIL -> PASS"), "{text}");
}

/// None of these is proof of a change, but the hook cannot tell.
#[test]
#[ignore = "requires paired Node executables"]
fn a_new_file_where_none_was_or_in_a_listed_folder_withholds_the_fix() {
    let b = bed();
    b.store(LISTS);
    let root = &b.f.settings.root;
    fs::create_dir(root.join("__snapshots__")).unwrap();
    for new in [
        "vitest.config.ts",
        "__snapshots__/x.test.mjs.snap",
        "lib/new.mjs",
    ] {
        let new = root.join(new);
        fs::write(&new, "").unwrap();
        b.withheld("its inputs cannot be compared here");
        fs::remove_file(&new).unwrap();
    }
    // Its names are the old ones again, but the hook sees only that it changed.
    b.withheld("its inputs cannot be compared here");
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_unchanged_listed_folder_holds_back_nothing() {
    let b = bed();
    b.store(LISTS);
    let text = batch(&b.f, &b.id).0.expect("the fix");
    assert!(text.contains("FAIL -> PASS"), "{text}");
}

/// The disk is as the store has it. But the store does not say that the pass is
/// one of these inputs.
#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_that_does_not_count_at_the_key_is_withheld() {
    let b = bed();
    b.store(LISTS);
    for (sql, undo, why) in [
        (
            "UPDATE test_file_keys SET pending='queued'",
            "UPDATE test_file_keys SET pending=NULL",
            "it has no key now",
        ),
        (
            "UPDATE test_file_keys SET key='~'||key; UPDATE known_states SET validity='stale'",
            "UPDATE test_file_keys SET key=substr(key,2); UPDATE known_states SET validity='current'",
            "it has no key now",
        ),
        (
            "UPDATE test_files SET updated_by='~'||updated_by",
            "UPDATE test_files SET updated_by=substr(updated_by,2)",
            "its inputs cannot be compared here",
        ),
    ] {
        b.store(sql);
        b.withheld(why);
        b.store(undo);
    }
    // Again the pass of its own run at this key.
    let text = batch(&b.f, &b.id).0.expect("the fix");
    assert!(text.contains("FAIL -> PASS"), "{text}");
}

/// The store has the edit already, and no key for it yet.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_without_its_key_withholds_the_fix() {
    let b = bed();
    fs::write(b.f.settings.root.join("lib/dep.mjs"), "export default 2;").unwrap();
    b.recorded_as_on_disk(["lib/dep.mjs"], WITHDRAWN);
    b.withheld("it has no key now");
}

/// The disk still has what the hook read of it, and the store moved on.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_that_is_stored_before_the_look_withholds_the_fix() {
    let b = bed();
    let writer = b.f.service.writers[0].clone();
    BEFORE_LOOK.set(Some(Box::new(move || write(&writer, WITHDRAWN))));
    b.withheld("its result or key changed");
    assert!(BEFORE_LOOK.take().is_none());
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_between_the_snapshot_and_the_look_withholds_the_fix() {
    let b = bed();
    let file = b.f.settings.root.join("lib/dep.mjs");
    BEFORE_LOOK.set(Some(Box::new(move || {
        fs::write(file, "export default 2;").unwrap();
    })));
    b.withheld("an input changed");
}

/// Each hears it once, and one that hears it first takes it from nobody.
#[test]
#[ignore = "requires paired Node executables"]
fn each_session_hears_the_fix_once() {
    let b = bed();
    for session in ["s", "t"] {
        let text = batch_in(&b.f, &b.id, session, false).0.expect(session);
        assert!(text.contains("FAIL -> PASS"), "{text}");
    }
    for session in ["s", "t"] {
        assert_eq!(batch_in(&b.f, &b.id, session, false).0, None);
    }
    b.free();
    assert_eq!(batch_in(&b.f, &b.id, "t", false).0, None);
}

const UNSURE: &str = "workspace not confirmed";

impl Bed {
    /// `y` runs with `text`. The engine is held again after it.
    fn other(&self, text: &str) {
        let _ = fs::remove_file(&self.busy);
        let root = &self.f.settings.root;
        fs::write(root.join("y.test.mjs"), text).unwrap();
        let refresh = || Request::Refresh {
            root: root.clone(),
            registration: self.id.clone(),
            files: true,
        };
        let failed = i64::from(text == FAIL);
        wait(|| {
            let run = Request::Run {
                root: root.clone(),
                registration: self.id.clone(),
                files: vec![TestFileRef::new("app", "y.test.mjs")],
                promote_ms: 5000,
            };
            let _ = self.f.service.dispatch(refresh(), end());
            let _ = self.f.service.dispatch(run, end());
            let status = Request::Status {
                root: root.clone(),
                registration: self.id.clone(),
                files: true,
            };
            let v = self.f.service.dispatch(status, end()).unwrap();
            let y = &v["files"][1];
            v["observation"]["ready"].as_bool() == Some(true)
                && y["current"].as_bool() == Some(true)
                && y["known"]["fail"].as_i64() == Some(failed)
        });
        fs::write(&self.busy, "").unwrap();
    }
    /// The first hook always has the failure. Whether it is sure of it.
    fn sure(&self) -> bool {
        let text = batch(&self.f, &self.id).0.expect("the failure");
        assert!(text.contains("PASS -> FAIL"), "{text}");
        assert_eq!(batch(&self.f, &self.id).0, None);
        !text.contains(UNSURE) && !text.contains("stale")
    }
}

/// 032-669: the same proof for a failure.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_of_what_is_on_disk_is_told_without_a_doubt() {
    let b = bed_of(false);
    assert!(b.sure());
    // It counts as told, also when the engine answers again.
    b.free();
    assert_eq!(batch(&b.f, &b.id).0, None);
    // Another test file is no input of it.
    let b = bed_of(false);
    let new = b.f.settings.root.join("new.test.mjs");
    BEFORE_LOOK.set(Some(Box::new(move || fs::write(new, PASS).unwrap())));
    assert!(b.sure() && BEFORE_LOOK.take().is_none());
}

/// No proof costs the failure its place in the message.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_without_proof_is_told_as_not_confirmed() {
    type Change = fn(&Bed);
    let changes: [(&str, Change); 5] = [
        ("an edited input", |b| {
            thread::sleep(Duration::from_millis(20));
            fs::write(b.f.settings.root.join("x.test.mjs"), PASS).unwrap();
        }),
        ("a file where none was", |b| {
            fs::write(b.f.settings.root.join("vitest.config.ts"), "").unwrap();
        }),
        ("no key", |b| b.store(WITHDRAWN)),
        ("a list over the limit", |b| {
            b.store("UPDATE environment_walks SET files='[\"'||hex(zeroblob(2200000))||'\"]'");
        }),
        ("an edit that is stored before the look", |b| {
            let writer = b.f.service.writers[0].clone();
            BEFORE_LOOK.set(Some(Box::new(move || write(&writer, WITHDRAWN))));
        }),
    ];
    for (what, change) in changes {
        let b = bed_of(false);
        change(&b);
        assert!(!b.sure(), "{what}");
    }
}

/// The proof keeps the time to print the message: too late for the look at the
/// disk, and too late even to read from the store what to look at.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_with_no_time_for_its_proof_is_told_as_not_confirmed() {
    for (seam, lists) in [(&BEFORE_LOOK, 1), (&AFTER_UNANSWERED, 0)] {
        let b = bed_of(false);
        // A report is reserved for 5 s at most.
        let by = Instant::now() + Duration::from_secs(4);
        let late = by - Duration::from_millis(490);
        seam.set(Some(Box::new(move || {
            thread::sleep(late.saturating_duration_since(Instant::now()));
        })));
        let hook = event(
            Harness::ClaudeCode,
            "main",
            None,
            Event::PostToolBatch { edited: false },
        );
        let request = Request::Hook {
            registration: b.id.clone(),
            root: b.f.settings.root.clone(),
            hook,
        };
        LISTED.take();
        let reply = Reply::decode(&b.f.service.dispatch(request, by).unwrap()).unwrap();
        assert_eq!(LISTED.take(), lists);
        assert!(seam.take().is_none());
        let Reply::Answer {
            answer: Answer::Context(text),
            ..
        } = reply
        else {
            panic!("the failure")
        };
        assert!(text.as_str().unwrap().contains(UNSURE));
    }
}

/// Of two failures one is proven. The message then speaks for none.
#[test]
#[ignore = "requires paired Node executables"]
fn a_message_is_sure_only_with_the_proof_of_each_failure() {
    let b = bed_of(false);
    b.other(FAIL);
    thread::sleep(Duration::from_millis(20));
    fs::write(b.f.settings.root.join("y.test.mjs"), PASS).unwrap();
    let text = batch(&b.f, &b.id).0.expect("the failures");
    assert!(
        text.contains("] x.test.mjs") && text.contains("] y.test.mjs"),
        "{text}"
    );
    assert!(text.contains(UNSURE), "{text}");
}

/// Also in the hook of an edit, whose own proof of a fix (032-640) is for
/// passes alone: it reads and looks once, for both.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_and_a_fix_are_proven_with_one_look() {
    let b = bed_of(false);
    let hook = |session, edited| batch_in(&b.f, &b.id, session, edited).0.expect("news");
    b.other(FAIL);
    for session in ["s", "t"] {
        hook(session, false);
    }
    b.free();
    run(&b.f, &b.id, PASS);
    for session in ["s", "t"] {
        hook(session, false);
    }
    run(&b.f, &b.id, FAIL);
    b.other(PASS);
    for (session, edited) in [("s", false), ("t", true)] {
        LISTED.take();
        let text = hook(session, edited);
        assert_eq!(LISTED.take(), 2, "{text}");
        assert!(
            text.contains("PASS -> FAIL") && text.contains("FAIL -> PASS"),
            "{text}"
        );
        assert!(!text.contains(UNSURE), "{text}");
    }
}

/// The lists of one file fit in the limit. The pass waits, not the failure.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_has_its_proof_before_any_pass() {
    let b = bed_of(false);
    // `y` is told as failed, then `x` is news again beside the fix of `y`.
    b.other(FAIL);
    for session in ["s", "t"] {
        batch_in(&b.f, &b.id, session, false)
            .0
            .expect("both failures");
    }
    b.free();
    run(&b.f, &b.id, PASS);
    for session in ["s", "t"] {
        batch_in(&b.f, &b.id, session, false)
            .0
            .expect("the fix of x");
    }
    run(&b.f, &b.id, FAIL);
    b.other(PASS);
    b.store(
        r#"UPDATE environment_walks SET files='["q"'||
        replace(hex(zeroblob(30000)),'00',',"'||hex(zeroblob(45))||'"')||']'"#,
    );
    for session in ["s", "t"] {
        let text = batch_in(&b.f, &b.id, session, false)
            .0
            .expect("the failure");
        assert!(
            text.contains("] x.test.mjs") && !text.contains("] y.test.mjs"),
            "{text}"
        );
        assert!(!text.contains(UNSURE), "{text}");
    }
}
