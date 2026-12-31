//! 032-607: a saved fix while the engine gives no answer at all. The hook
//! proves it by itself: the inputs on disk are those of the recorded key.
use super::*;
use crate::hook_read::BEFORE_LOOK;
use squeal_engine::revision::{Disk, Source};

#[path = "after_edit.rs"]
mod after_edit;

const FIXED: &str = "import './lib/dep.mjs';import test from 'node:test';test('works',()=>{});";
const DEP: &str = "export default 1;";
/// What the first step of an edit stores beside the rows of the changed files.
const WITHDRAWN: &str = "UPDATE main.test_file_keys SET key=NULL;
    UPDATE main.known_states SET validity='stale' WHERE validity='current';";
const OTHER: &str = "UPDATE main.known_states SET observed_at=observed_at+1
    WHERE check_id IN (SELECT id FROM checks WHERE test_path='y.test.mjs');";

/// As Vitest does for the snapshot of each test file, and for the files of its
/// configuration. This repository has none of them.
const ABSENT: &str = "UPDATE test_files SET closure_paths=json_insert(closure_paths,'$[#]',
    '__snapshots__/x.test.mjs.snap') WHERE path='x.test.mjs';
    UPDATE environment_walks SET files='[\"vitest.config.ts\"]';";
const LISTS: &str = "UPDATE test_files SET closure_paths=json_insert(closure_paths,'$[#]','lib/')
    WHERE path='x.test.mjs';";

/// A peer at another key listed the files last.
const PEER: &str = "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at)
        VALUES('peer','/peer','/git',0,1);
    INSERT INTO main.test_file_keys(worktree_id,project,path,key,revision,pending)
        SELECT 'peer',project,path,'~'||key,revision,NULL FROM test_file_keys;
    UPDATE test_files SET updated_by='peer';";

/// A `batch` hook compares nothing after this, and logs `UNCOMPARED`: it keeps the
/// last 500 of its 1800 ms for its message. It asks the engine until about 1200.
pub(super) const COMPARES: Duration = Duration::from_millis(1300);
pub(super) const UNCOMPARED: &str = "its inputs cannot be compared here";

struct Bed {
    f: Fixture,
    id: String,
    busy: PathBuf,
}

/// The failure of `x` is told and its fix is saved. Then the engine is held.
fn bed() -> Bed {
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
    run(&f, &id, FAIL);
    for session in ["s", "t"] {
        let text = batch_in(&f, &id, session, false).0.expect("the failure");
        assert!(text.contains("PASS -> FAIL"), "{text}");
    }
    run(&f, &id, FIXED);
    fs::write(&busy, "").unwrap();
    logged();
    write(&f.service.writers[0], ABSENT);
    Bed { f, id, busy }
}

impl Bed {
    fn store(&self, sql: &'static str) {
        write(&self.f.service.writers[0], sql);
    }
    /// A hook that had time to compare, and its line in the log. On a slow machine
    /// one can have none left, and then it tells nothing.
    fn hook(&self) -> (Option<String>, String) {
        self.hook_after(|| {})
    }
    fn hook_after(&self, before: impl Fn()) -> (Option<String>, String) {
        for _ in 0..5 {
            before();
            let (text, took) = batch(&self.f, &self.id);
            let line = logged().pop().unwrap_or_default();
            if text.is_some() || took < COMPARES || !line.contains(UNCOMPARED) {
                return (text, line);
            }
        }
        panic!("no hook had time to compare");
    }
    fn fix(&self) -> String {
        let (text, line) = self.hook();
        text.unwrap_or_else(|| panic!("the fix: {line}"))
    }
    /// The hook has the fix, does not tell it, and the log says why.
    fn withheld(&self, why: &str) {
        let (text, line) = self.hook();
        assert_eq!(text, None);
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
    let other_run = || {
        b.store(OTHER);
        let writer = b.f.service.writers[0].clone();
        BEFORE_LOOK.set(Some(Box::new(move || write(&writer, OTHER))));
    };
    let (text, line) = b.hook_after(other_run);
    let text = text.unwrap_or_else(|| panic!("the fix: {line}"));
    assert!(
        text.contains("FAIL -> PASS") && text.contains("workspace not confirmed"),
        "{text}"
    );
    for _ in 0..2 {
        other_run();
        assert_eq!(batch(&b.f, &b.id).0, None);
    }
    let looked = BEFORE_LOOK.take().is_none();
    assert!(!looked, "a look without a fix to tell");
    b.free();
    assert_eq!(batch(&b.f, &b.id).0, None);
    // Only the tests of a machine wait for its list (032-1211).
    let asked = "SELECT count(*) FROM meta WHERE key GLOB 'dev.ledger.*.asked'";
    let rows = writer::snapshot(&b.f.service.scratch, StoreKind::Main, |tx| {
        tx.query_row(asked, [], |r| r.get::<_, i64>(0))
    });
    assert_eq!(rows.unwrap(), 0);
}

/// The list after the next edit names the fixed file too and leaves its row
/// alone, so that row has an older revision than the list (032-1233).
#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_is_told_whose_row_a_later_list_left() {
    let b = bed();
    left(&b.f, "x.test.mjs");
    let text = b.fix();
    assert!(text.contains("FAIL -> PASS"), "{text}");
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
    let text = b.fix();
    assert!(text.contains("FAIL -> PASS"), "{text}");
}

/// The engine has not read any of these changes. A result depends on them, but
/// no list that the hook compares names them. So only the engine may say that a
/// result is current, however well the hook's own proof went (032-669).
#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_from_before_other_settings_or_packages_is_never_told_as_current() {
    for (file, text) in [
        ("squeal.config.json", r#"{"runner":{"tierSize":3}}"#),
        ("node_modules/.package-lock.json", "{}"),
        ("declared/new.json", "{}"),
    ] {
        let b = bed();
        let changed = b.f.settings.root.join(file);
        fs::create_dir_all(changed.parent().unwrap()).unwrap();
        fs::write(changed, text).unwrap();
        if let Some(told) = batch(&b.f, &b.id).0 {
            assert!(told.contains("workspace not confirmed"), "{file}: {told}");
        }
    }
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
        b.withheld(UNCOMPARED);
        fs::remove_file(&new).unwrap();
    }
    // Its names are the old ones again, but the hook sees only that it changed.
    b.withheld(UNCOMPARED);
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_unchanged_listed_folder_holds_back_nothing() {
    let b = bed();
    b.store(LISTS);
    let text = b.fix();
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
            "UPDATE main.test_file_keys SET pending='queued'",
            "UPDATE main.test_file_keys SET pending=NULL",
            "it has no key now",
        ),
        (
            "UPDATE main.test_file_keys SET key='~'||key; UPDATE main.known_states SET validity='stale'",
            "UPDATE main.test_file_keys SET key=substr(key,2); UPDATE main.known_states SET validity='current'",
            "it has no key now",
        ),
        (
            "UPDATE test_files SET updated_by='~'||updated_by",
            "UPDATE test_files SET updated_by=substr(updated_by,2)",
            UNCOMPARED,
        ),
        // A listing leaves such a row where it is (032-1221).
        (
            PEER,
            "UPDATE main.test_file_keys SET key=substr(key,2) WHERE worktree_id='peer'",
            UNCOMPARED,
        ),
    ] {
        b.store(sql);
        b.withheld(why);
        b.store(undo);
    }
    // The last undo gave the peer the same key. So its list counts here too.
    // Again the pass of its own run at this key.
    let text = b.fix();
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
