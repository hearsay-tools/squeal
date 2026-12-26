//! 032-926: a hook does not end with "workspace not confirmed" and time left
//! over. After an edit that is still open it reads what is recorded, and has the
//! engine compare once after that, about the files of its message.
use super::*;
use crate::hook_read::BEFORE_QUESTION;

struct Bed {
    f: Fixture,
    id: String,
    busy: PathBuf,
}

/// The agent has edited, and the run of that has ended. From here on the engine
/// answers only once a hook asks about the files of its message.
fn bed(text: &str) -> Bed {
    let (f, id) = live_with(|s| {
        s.git = s.root.parent().unwrap().join("git");
        fs::write(&s.git, GIT).unwrap();
        fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
    });
    let busy = PathBuf::from(format!("{}.busy", f.settings.git.display()));
    let start = Origin::Start {
        source: Some("startup".into()),
    };
    lifecycle(&f, Harness::ClaudeCode, "main", start);
    batch(&f, &id).0.expect("the start message");
    if text == PASS {
        run(&f, &id, FAIL);
        batch(&f, &id).0.expect("the failure");
    }
    assert_eq!(batch_of(&f, &id, true).0, None);
    run(&f, &id, text);
    fs::write(&busy, "").unwrap();
    Bed { f, id, busy }
}

impl Bed {
    fn engine(&self) -> crate::registration::Handle {
        let mut registry = self.f.service.registry.lock().unwrap();
        let entry = registry.engine(&self.f.settings.root, end()).unwrap();
        entry.unwrap().handle.clone()
    }
    /// The next hook. `meanwhile` comes after its read, before its question.
    fn told(&self, meanwhile: impl FnOnce() + 'static) -> String {
        let busy = self.busy.clone();
        BEFORE_QUESTION.set(Some(Box::new(move || {
            meanwhile();
            fs::remove_file(busy).unwrap();
        })));
        let told = batch(&self.f, &self.id).0;
        assert!(BEFORE_QUESTION.take().is_none(), "no question: {told:?}");
        told.expect("the news")
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn news_of_an_open_edit_is_confirmed_by_one_comparison_after_the_read() {
    for (text, change) in [(FAIL, "PASS -> FAIL"), (PASS, "FAIL -> PASS")] {
        let b = bed(text);
        let told = b.told(|| ());
        assert!(told.contains(change), "{told}");
        assert!(!told.contains("not confirmed"), "{told}");
        assert!(!told.contains("stale"), "{told}");
        assert_eq!(batch(&b.f, &b.id).0, None);
    }
}

/// The question comes after the edit, so it is about the edited tree.
#[test]
#[ignore = "requires paired Node executables"]
fn a_change_before_the_question_leaves_the_failure_unconfirmed() {
    // The engine may have listed the change already. Then a run of the test is
    // pending, or no test reads the new file.
    let changes = [
        ("x.test.mjs", "import './new.mjs';", "revision 2 pending"),
        ("new.mjs", "", "No result for new.mjs"),
    ];
    for (name, text, listed) in changes {
        let b = bed(FAIL);
        let path = b.f.settings.root.join(name);
        let told = b.told(move || fs::write(path, text).unwrap());
        assert!(told.contains("PASS -> FAIL"), "{name}: {told}");
        let open = told.contains("workspace not confirmed");
        assert!(open || told.contains(listed), "{name}: {told}");
    }
}

/// The hook before this one gave its comparison up, so this one makes none
/// before it reads. The engine is ready again.
#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_after_one_without_an_answer_asks_about_its_news() {
    let b = bed(FAIL);
    // Without an open edit.
    b.engine().set_edit("s\nmain".into(), None);
    b.engine().late(true);
    let told = b.told(|| ());
    assert!(told.contains("PASS -> FAIL"), "{told}");
    assert!(!told.contains("not confirmed"), "{told}");
}

/// An engine that gives no answer costs no news.
#[test]
#[ignore = "requires paired Node executables"]
fn a_comparison_that_does_not_end_leaves_the_failure_as_recorded() {
    let b = bed(FAIL);
    let (told, took) = batch(&b.f, &b.id);
    let told = told.expect("the failure");
    assert!(took < Duration::from_millis(1800), "{took:?}");
    assert!(told.contains("PASS -> FAIL"), "{told}");
    assert!(told.contains("workspace not confirmed"), "{told}");
    fs::remove_file(&b.busy).unwrap();
    assert_eq!(batch(&b.f, &b.id).0, None);
}
