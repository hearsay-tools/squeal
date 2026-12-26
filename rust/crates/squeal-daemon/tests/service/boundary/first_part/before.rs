//! 032-634: the hook before an edit asks the store alone. A daemon that has just
//! started knows nothing yet of what changed while it was stopped.
use super::*;

impl Repo {
    /// What the hook before an edit denies.
    fn edit(&self) -> Option<String> {
        let tool = Event::Before {
            tool: "Edit".into(),
            command: None,
            cwd: "/".into(),
            stays: false,
        };
        let hook = event(Harness::ClaudeCode, "main", None, tool);
        match call(&self.f, &self.id, hook.clone()).unwrap() {
            Reply::Answer {
                report: Some(report),
                answer: Answer::Deny(text),
                ..
            } => {
                vote(&self.f, &self.id, &hook, report, true);
                Some(text.as_str().unwrap().into())
            }
            Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            } => None,
            _ => panic!("expected an answer to an edit"),
        }
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_that_no_look_has_found_yet_is_told_before_a_later_edit() {
    let mut r = Repo::new();
    let root = r.f.settings.root.clone();
    r.f.service.unregister(&root, &r.id, end()).unwrap();
    // No host starts, so nothing of this is listed.
    fs::write(r.beside("hold"), "").unwrap();
    fs::write(root.join("x.test.mjs"), FAIL).unwrap();
    r.id = r.f.register();
    assert_eq!(r.edit(), None);
    wait_for(|| r.keys() == 0);
    assert_eq!(r.edit(), None);
    fs::remove_file(r.beside("hold")).unwrap();
    wait_for(|| r.ended("x", FAIL));
    let told = r.edit().expect("the failure that was found since");
    assert!(told.contains("PASS -> FAIL"), "{told}");
    assert!(told.contains("x.test.mjs"), "{told}");
    assert_eq!(r.edit(), None);
}
