//! A pass that lands after a hook of the agent, and a next call that changes
//! nothing. The hook of Codex does not say that, and neither does the one of
//! Claude Code after a shell command, so it counts as one after an edit. The
//! engine confirms the pass at once all the same (032-904, 032-926).
use super::*;
use std::cell::Cell;

/// Marks each run with a byte in `runs`, fails in the first `red` of them, and
/// stays in run `n` while `hold<n>` exists.
fn text(dir: &str, red: usize) -> String {
    format!(
        "import test from 'node:test';
import {{appendFileSync,existsSync,readFileSync}} from 'node:fs';
appendFileSync('{dir}/runs','x');
const n=readFileSync('{dir}/runs','utf8').length;
test('works',async()=>{{
 while(existsSync('{dir}/hold'+n))await new Promise(r=>setTimeout(r,10));
 if(n<={red})throw Error('red');
}});"
    )
}

struct Bed {
    host: Harness,
    f: Fixture,
    id: String,
    dir: PathBuf,
    /// The time of its slowest hook.
    slowest: Cell<Duration>,
}
impl Bed {
    fn new(host: Harness) -> Self {
        let (f, id) = live_with(|_| ());
        let start = Origin::Start {
            source: Some("startup".into()),
        };
        disposition_in(&f, host, ("s", "main"), start).unwrap();
        let dir = f.settings.root.parent().unwrap().to_owned();
        let slowest = Cell::default();
        let bed = Self {
            host,
            f,
            id,
            dir,
            slowest,
        };
        bed.hook().expect("the start");
        bed
    }
    fn hold(&self, n: usize) -> PathBuf {
        let path = self.dir.join(format!("hold{n}"));
        fs::write(&path, "").unwrap();
        path
    }
    fn write(&self, red: usize) {
        fs::remove_file(self.dir.join("runs")).ok();
        let text = text(self.dir.to_str().unwrap(), red);
        fs::write(self.f.settings.root.join("x.test.mjs"), text).unwrap();
        let refresh = Request::Refresh {
            root: self.f.settings.root.clone(),
            registration: self.id.clone(),
            files: true,
            rest: false,
        };
        self.f.service.dispatch(refresh, end()).unwrap();
    }
    fn count(&self, sql: &str) -> i64 {
        writer::snapshot(&self.f.service.scratch, StoreKind::Main, |tx| {
            tx.query_row(sql, [], |r| r.get(0))
        })
        .unwrap()
    }
    fn landed(&self, outcome: &str) {
        let sql = format!(
            "SELECT count(*) FROM known_states s JOIN checks c ON c.id=s.check_id
             WHERE c.kind='test' AND s.outcome='{outcome}' AND s.validity='current'"
        );
        wait(|| self.count(&sql) == 1);
    }
    fn began(&self, n: usize) {
        wait(|| fs::read(self.dir.join("runs")).is_ok_and(|b| b.len() == n));
    }
    /// The hook of a call that names no file, and so may be an edit.
    fn hook(&self) -> Option<String> {
        let tool = match self.host {
            Harness::Codex => Event::PostToolUse,
            _ => Event::PostToolBatch { edited: true },
        };
        let hook = event(self.host, "main", None, tool);
        let request = Request::Hook {
            registration: self.id.clone(),
            root: self.f.settings.root.clone(),
            hook: Hook::decode(&hook.encode().unwrap()).unwrap(),
        };
        let began = Instant::now();
        let end = began + Duration::from_millis(1800);
        let reply = self.f.service.dispatch(request, end).unwrap();
        self.slowest.set(self.slowest.get().max(began.elapsed()));
        let Reply::Answer {
            report: Some(report),
            answer: Answer::Context(text),
            ..
        } = Reply::decode(&reply).unwrap()
        else {
            return None;
        };
        vote(&self.f, &self.id, &hook, report, true);
        Some(text.as_str().unwrap().into())
    }
    /// The hook gives the engine twice its last comparison and 0.1 s, at most
    /// 0.6 s, and else tells the pass as recorded. A slow computer gets all of it,
    /// and its engine has published the pass before. `None` if it needed more, now
    /// or in an earlier hook: after a wait in vain the next hooks do not wait.
    fn confirms(&self) -> Option<String> {
        let handle = {
            let mut registry = self.f.service.registry.lock().unwrap();
            let engine = registry.engine(&self.f.settings.root, end()).unwrap();
            engine.unwrap().handle.clone()
        };
        wait(|| handle.last().is_ok_and(|o| o.ready || o.stands));
        handle.compared_in(250);
        let told = self.hook().expect("the pass");
        assert!(told.contains("FAIL -> PASS"), "{told}");
        if told.contains("not confirmed") {
            let slowest = self.slowest.get();
            eprintln!("the engine did not confirm the pass; slowest hook: {slowest:?}");
            assert!(slowest >= Duration::from_millis(600), "{told}");
            return None;
        }
        assert!(!told.contains("stale"), "{told}");
        assert_eq!(self.hook(), None);
        Some(told)
    }
}

/// The pass of `bed` is told once, and as confirmed.
fn confirmed(bed: impl Fn() -> Bed) -> String {
    const TRIES: usize = 5;
    for n in 1..=TRIES {
        if let Some(told) = bed().confirms() {
            return told;
        }
        eprintln!("try {n} of {TRIES}: a slow engine");
    }
    panic!("no pass was confirmed in {TRIES} tries");
}

/// The failure is told, and then its file passes at the same content.
fn flipped(host: Harness) -> Bed {
    let b = Bed::new(host);
    let held = b.hold(2);
    b.write(1);
    b.landed("fail");
    let told = b.hook().expect("the failure");
    assert!(told.contains("PASS -> FAIL"), "{told}");
    b.began(2);
    fs::remove_file(held).unwrap();
    b.landed("pass");
    b
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_second_look_that_passes_is_told_as_flaky() {
    for host in [Harness::Codex, Harness::ClaudeCode] {
        let told = confirmed(|| flipped(host));
        assert!(told.contains("Flaky: FAIL -> PASS"), "{told}");
    }
}

/// The engine answers for the state after that edit, so the hook proves the
/// pass by itself, and marks it so. That the test is flaky does not depend on
/// who confirms it, and no later hook would say so.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_beside_the_pass_does_not_cost_the_word_flaky() {
    let b = flipped(Harness::ClaudeCode);
    fs::write(b.f.settings.root.join("beside.mjs"), "").unwrap();
    // On a slow computer a hook can have no time for its proof, or the engine has
    // seen the edit before it. Whoever tells the pass, it is told once.
    let (pass, hint) = ("Flaky: FAIL -> PASS", "No result for beside.mjs: ");
    let mut told = Vec::new();
    wait(|| {
        told.extend(b.hook());
        [pass, hint]
            .iter()
            .all(|s| told.iter().any(|t| t.contains(s)))
    });
    let all = told.join("\n");
    assert_eq!(all.matches("PASS  [app] x.test.mjs").count(), 1, "{all}");
    assert_eq!(all.matches(hint).count(), 1, "{all}");
    let own = told.iter().find(|t| t.contains(pass)).unwrap();
    let marked = own.contains("stale, observed at");
    assert_eq!(own.contains("workspace not confirmed"), marked, "{own}");
    assert_eq!(b.hook(), None);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_that_lands_after_the_hook_of_its_edit_is_confirmed() {
    for host in [Harness::Codex, Harness::ClaudeCode] {
        confirmed(|| {
            let b = Bed::new(host);
            b.write(9);
            b.landed("fail");
            b.hook().expect("the failure");
            b.began(2);
            wait(|| b.count("SELECT count(*) FROM runs WHERE ended_at IS NULL") == 0);
            let held = b.hold(1);
            b.write(0);
            b.began(1);
            assert_eq!(b.hook(), None);
            fs::remove_file(held).unwrap();
            b.landed("pass");
            b
        });
    }
}
