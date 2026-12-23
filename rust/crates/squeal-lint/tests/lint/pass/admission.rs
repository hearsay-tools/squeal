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
                pending: false,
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

/// 032-381: a host that has not answered yet is no refusal. A pending gate
/// ends only this pass's part loop with a wake, adds no wait row and keeps a
/// prior real refusal; a grant still clears it.
#[test]
fn a_pending_gate_records_nothing_and_keeps_a_real_refusal() {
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
    let wait = || db.lock().unwrap().meta("lint-cpu-wait:w").unwrap();
    let gate = |pending, cause| LintGate {
        pending,
        limit: 1.,
        busy: None,
        cause,
    };
    let active = Cell::new(false);
    let mut answers = vec![
        None,
        Some(gate(true, LintWaitCause::Queue)),
        Some(gate(false, LintWaitCause::Queue)),
        Some(gate(true, LintWaitCause::Share)),
        None,
    ]
    .into_iter();
    let mut admit = |_| match answers.next().unwrap() {
        Some(gate) => Err(gate),
        None if active.get() => unreachable!("one part at a time"),
        None => {
            active.set(true);
            Ok(Charge(&active))
        }
    };
    let rev = revision(root, 1, &names, "00.js");
    // No answer yet: one part ran, the backlog part waits, nothing recorded.
    let pending = pass
        .run_admitted(&rev, &lint, || false, &mut admit)
        .unwrap();
    assert_eq!((pending.linted, pending.wake_at), (16, Some(3000)));
    assert_eq!(wait(), None, "a pending answer adds no wait row");
    // A real refusal is recorded; a later pending answer keeps it as it is.
    let busy = pass
        .run_admitted(&rev, &lint, || false, &mut admit)
        .unwrap();
    assert_eq!((busy.linted, busy.wake_at), (0, Some(3000)));
    let refused = wait().unwrap();
    assert!(refused.contains("\"cause\":\"queue\""), "{refused}");
    let again = pass
        .run_admitted(&rev, &lint, || false, &mut admit)
        .unwrap();
    assert_eq!((again.linted, again.wake_at), (0, Some(3000)));
    assert_eq!(wait().as_deref(), Some(refused.as_str()), "kept untouched");
    let done = pass
        .run_admitted(&rev, &lint, || false, &mut admit)
        .unwrap();
    assert_eq!((done.linted, done.wake_at), (2, None));
    assert_eq!(wait(), None, "a grant clears the real refusal");
    assert!(!active.get());
}
