//! 032-569: a Stop while the vote of an earlier hook waits for the store.
use super::*;
use crate::socket::native::{Operation, Prior, Reply as Native};

const FAST: Event = Event::Stop {
    active: false,
    guarded: false,
};
const SLOW: Event = Event::StopSlow { guarded: false };

impl Pair {
    fn native(&self, op: Operation, hook: &Hook, by: Instant) -> Result<Native, Refusal> {
        let request = Request::Native {
            settings: self.f.settings.clone(),
            op: op.clone(),
            hook: hook.clone(),
        };
        let value = self.f.service.dispatch(request, by)?;
        Ok(Native::decode(&op, hook, &value).unwrap())
    }

    /// The calls of the shipping client for one Stop, inside its 1.8 s.
    fn stop(&self, event: Event) -> Result<Reply, Refusal> {
        let by = Instant::now() + BUDGET;
        let hook = stop(event);
        let engine = Some(self.id.clone());
        let Native::Prelude { stamp, .. } =
            self.native(Operation::preflight(engine.clone()), &hook, by)?
        else {
            panic!("no stamp")
        };
        let prior = Prior::Expected(stamp.unwrap());
        let Native::Hook { reply, .. } =
            self.native(Operation::Admit { engine, prior }, &hook, by)?
        else {
            panic!("no reply")
        };
        Ok(reply)
    }

    /// `x` fails and `hook` prints it.
    fn printed(&self, print: impl FnOnce() -> Reply) -> ReportId {
        let start = self.start();
        let (report, _) = told(call(&self.f, &self.id, start.clone()).unwrap());
        vote(&self.f, &self.id, &start, report, true);
        run(&self.f, &self.id, FAIL);
        self.settled(&self.f.settings.root, &self.id);
        let Reply::Answer {
            report: Some(report),
            ..
        } = print()
        else {
            panic!("no news")
        };
        report
    }

    /// A peer's write holds the store from before the vote for `hook` until
    /// `then` has run, `after` that vote. Also whether the vote counts.
    fn beside_a_long_write<T>(
        &self,
        hook: Hook,
        report: ReportId,
        after: Duration,
        then: impl FnOnce() -> T,
    ) -> (T, bool) {
        let (go, held) = std::sync::mpsc::channel::<()>();
        let held = std::sync::Mutex::new(held);
        let (begun, begins) = std::sync::mpsc::channel();
        let job = Job::new("peer", Priority::Edit, move |_| {
            begun.send(()).unwrap();
            let _ = held.lock().unwrap().recv();
            Ok(())
        });
        let writer = self.f.writers.as_ref().unwrap().writer(StoreKind::Main);
        let long = writer.submit(job).unwrap();
        begins.recv().unwrap();
        let sent = Instant::now();
        let action = Action::Verdict {
            report,
            accepted: true,
        };
        let request = Request::Hook {
            registration: self.id.clone(),
            root: self.f.settings.root.clone(),
            hook: Hook { action, ..hook },
        };
        let depth = writer.stats().depth;
        let result = thread::scope(|scope| {
            let vote = scope.spawn(|| self.f.service.dispatch(request, sent + BUDGET));
            crate::poll::until(end(), 2, || writer.stats().depth > depth);
            crate::poll::until(end(), 2, || sent.elapsed() >= after);
            let value = then();
            go.send(()).unwrap();
            (value, vote.join().unwrap().is_ok())
        });
        drop(long.wait_until(end()));
        result
    }
}

fn stop(stop: Event) -> Hook {
    event(Harness::ClaudeCode, "main", None, stop)
}

/// Prints one failure. A second one is saved after that read, then a write
/// that lasts longer than the Stop holds the store.
fn a_stop_tells_both(after: Duration) {
    let p = Pair::new();
    let hook = after_a_tool(false);
    let report = p.printed(|| call(&p.f, &p.id, hook.clone()).unwrap());
    // `run` waits for the first file of the list.
    fs::write(p.f.settings.root.join("a.test.mjs"), FAIL).unwrap();
    run(&p.f, &p.id, FAIL);
    p.settled(&p.f.settings.root, &p.id);
    let (reply, counts) = p.beside_a_long_write(hook, report, after, || p.stop(FAST));
    let text = reply
        .map(news)
        .expect("the Stop said nothing: refused")
        .expect("the Stop said nothing");
    // The first one never counted as told.
    assert!(text.contains("a.test.mjs") && text.contains("x.test.mjs"));
    assert!(!counts);
}

/// The hook voted at the end of its time, so its vote could wait for longer
/// than the whole Stop.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_does_not_wait_for_an_earlier_vote() {
    a_stop_tells_both(Duration::ZERO);
}

/// The hook voted at once. It ends at 1.8 s, and the agent stops 1 s later.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_1_s_after_the_hook_tells_what_its_vote_did_not_cover() {
    a_stop_tells_both(BUDGET + Duration::from_secs(1));
}

/// It starts together with the fast one and was refused at once as busy. This
/// policy requires no slow suite, so its answer is silent.
#[test]
#[ignore = "requires paired Node executables"]
fn a_slow_stop_does_not_wait_for_an_earlier_vote() {
    let p = Pair::new();
    let hook = after_a_tool(false);
    let report = p.printed(|| call(&p.f, &p.id, hook.clone()).unwrap());
    let (reply, counts) = p.beside_a_long_write(hook, report, Duration::ZERO, || p.stop(SLOW));
    assert_eq!(reply.map(news), Ok(None));
    assert!(!counts);
}

/// The two halves of one Stop would else tell the same twice.
#[test]
#[ignore = "requires paired Node executables"]
fn a_slow_stop_leaves_the_vote_of_the_fast_one() {
    let p = Pair::new();
    let report = p.printed(|| p.stop(FAST).unwrap());
    let (_, counts) = p.beside_a_long_write(stop(FAST), report, Duration::ZERO, || p.stop(SLOW));
    assert!(counts);
}
