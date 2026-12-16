use super::*;
use std::cell::Cell;

struct Charge<'a>(&'a Cell<bool>);
impl Drop for Charge<'_> {
    fn drop(&mut self) {
        assert!(self.0.replace(false));
    }
}

#[test]
fn each_part_gets_its_own_permit_and_refusal_survives_until_grant() {
    let Some(dir) = fixture("eslint") else { return };
    let root = dir.path();
    fs::write(root.join("eslint.config.mjs"), CONFIG).unwrap();
    let names = (0..18).map(|i| format!("{i:02}.js")).collect::<Vec<_>>();
    for name in &names {
        fs::write(root.join(name), "1;").unwrap();
    }
    let names = names.iter().map(String::as_str).collect::<Vec<_>>();
    let scratch = tempfile::tempdir().unwrap();
    let db = store(scratch.path());
    let mut pass = LintPass::new(
        LintPassOptions::new(root, "w", LintTool::Eslint, ObjectFormat::Sha1, 26),
        db.clone(),
        EslintProvider::new(options(root)),
    );
    let lint = LintPolicy {
        include: vec!["*.js".into()],
        ..policy()
    };
    let active = Cell::new(false);
    let wait = || db.lock().unwrap().meta("lint-cpu-wait:w").unwrap();
    let mut attempts = vec![];
    let mut admit = |part| {
        assert!(!active.get());
        attempts.push(part);
        if attempts.len() == 2 {
            return Err(LintGate {
                limit: 1.,
                busy: None,
                cause: LintWaitCause::Queue,
            });
        }
        active.set(true);
        Ok(Charge(&active))
    };
    let rev = revision(root, 1, &names, "00.js");
    let first = pass
        .run_admitted(&rev, &lint, || false, &mut admit)
        .unwrap();
    assert_eq!((first.linted, first.wake_at), (16, Some(3000)));
    assert!(wait().unwrap().contains("\"cause\":\"queue\""));
    fs::write(root.join("16.js"), "debugger;").unwrap();
    let rev = revision(root, 2, &names, "16.js");
    let edit = pass.run_admitted(&rev, &lint, || true, &mut admit).unwrap();
    assert!(edit.interrupted && !active.get());
    assert_eq!(edit.linted, 1);
    assert!(wait().is_some());
    let done = pass
        .run_admitted(&rev, &lint, || false, &mut admit)
        .unwrap();
    assert_eq!((done.linted, done.wake_at), (1, None));
    assert_eq!(wait(), None);
    assert!(!active.get());
    use LintPart::*;
    assert_eq!(attempts, [Backlog, Backlog, Edit, Backlog]);
}
