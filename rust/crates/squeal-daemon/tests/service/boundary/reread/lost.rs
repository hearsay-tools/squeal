//! 032-576: a printed message whose vote never counts. A hook that prints at
//! its limit ends before its vote, so the check keeps what was told before.
use super::*;

#[derive(Clone, Copy, Debug)]
enum Lost {
    /// The vote comes when the report's time is over.
    Late,
    Refused,
    /// No hook came between the fix and the next failure.
    Unseen,
}

impl Pair {
    /// Prints that the check passes again. That never counts as told.
    fn lose(&self, how: Lost) {
        if matches!(how, Lost::Unseen) {
            return;
        }
        let hook = after_a_tool(false);
        let over = Instant::now() + BUDGET;
        let (reply, _) = self.run(&hook, &[], |_| ());
        let reply = reply.unwrap();
        let Reply::Answer {
            report: Some(report),
            ..
        } = &reply
        else {
            panic!("no report")
        };
        let report = report.clone();
        assert!(news(reply).unwrap().contains("FAIL -> PASS"));
        if matches!(how, Lost::Refused) {
            return vote(&self.f, &self.id, &hook, report, false);
        }
        crate::poll::until(end(), 2, || Instant::now() > over + BUDGET / 10);
        let action = Action::Verdict {
            report,
            accepted: true,
        };
        assert!(call(&self.f, &self.id, Hook { action, ..hook }).is_err());
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_after_a_fix_that_never_counted_as_told_is_told_once() {
    let p = Pair::new();
    fixed(&p);
    for how in [Lost::Late, Lost::Refused, Lost::Unseen] {
        p.lose(how);
        run(&p.f, &p.id, FAIL);
        let text = news(p.batch()).unwrap_or_else(|| panic!("never told: {how:?}"));
        assert!(text.contains("PASS -> FAIL"), "{text}");
        p.silent();
        // The same failure in a new run, without a pass between.
        run(&p.f, &p.id, &format!("{FAIL}//{how:?}"));
        p.settled(&p.f.settings.root, &p.id);
        p.silent();
        run(&p.f, &p.id, PASS);
    }
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    p.silent();
}
