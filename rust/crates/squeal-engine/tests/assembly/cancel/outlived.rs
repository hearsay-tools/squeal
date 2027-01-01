//! 032-1322. Work in the runner's own process that goes on after a cut: a
//! global setup, a plugin. What had ended is kept, and the process is gone
//! before the next run of its files begins.
use super::super::scratch::{project, spec};
use super::*;

const SUITE: &str = r#""checks":[{"name":"suite","runner":"vitest","at":"edit"}],"#;

/// `a` ends and `b` waits for the file `go`. With `setup` the global setup of
/// a run lasts while the file `gate` is there.
struct Bed {
    t: Scratch,
    e: WorktreeEngine,
    clock: Instant,
    /// What each run says of its end.
    said: Vec<String>,
}
impl Bed {
    fn new(name: &str, checks: &str, there: bool, setup: bool, busy: u32) -> Self {
        let t = Scratch::new(name);
        project(&t, "", &[], &[], "");
        let dir = t.0.to_str().unwrap().to_owned();
        t.write(
            "squeal.config.json",
            &format!(
                r#"{{{checks}"remote":{{"alwaysLocal":["*.test.mjs"]}},"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
            ),
        );
        t.write(
            "vitest.config.mjs",
            &format!(
                "import fs from 'node:fs';
const busy=(id)=>{{if(id.endsWith('heavy.mjs')){{fs.writeFileSync('{dir}/busy','');const end=Date.now()+{busy};while(Date.now()<end);}}}};
export default {{plugins:[{{name:'heavy',transform(code,id){{busy(id)}}}}],test:{{cache:false,include:['*.test.mjs'],globalSetup:{}}}}};",
                if setup { "['./setup.mjs']" } else { "[]" }
            ),
        );
        // Each says who it is, and whether one before it is still there.
        t.write(
            "setup.mjs",
            &format!(
                "import fs from 'node:fs';
export default async()=>{{
  const on=(pid)=>{{try{{process.kill(pid,0);return true}}catch{{return false}}}};
  const open=fs.existsSync('{dir}/open')?fs.readFileSync('{dir}/open','utf8').split(' ').filter(Boolean):[];
  if(open.some(on))fs.appendFileSync('{dir}/overlap','x');
  fs.appendFileSync('{dir}/open',process.pid+' ');
  while(fs.existsSync('{dir}/gate'))await new Promise(r=>setTimeout(r,10));
  fs.writeFileSync('{dir}/open','');
}};"
            ),
        );
        t.write("heavy.mjs", "export default 1;");
        spec(
            &t,
            "a.test.mjs",
            &format!("fs.appendFileSync('{dir}/a','x')"),
        );
        let wait = format!(
            "while(!fs.existsSync('{dir}/go'))await new Promise(r=>setTimeout(r,10));const name='./heavy.mjs';await import(/* @vite-ignore */name);await new Promise(r=>setTimeout(r,20000))"
        );
        spec(&t, "b.test.mjs", if setup { "" } else { &wait });
        if setup {
            fs::write(t.0.join("gate"), "").unwrap();
        }
        let mut e = if there {
            remote::loopback(&t, "vitest", "remote")
        } else {
            WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
        };
        e.enable_kit();
        let clock = Instant::now();
        let said = vec![];
        Self { t, e, clock, said }
    }
    fn has(&self, name: &str) -> bool {
        fs::read_to_string(self.t.0.join(name)).is_ok_and(|s| !s.is_empty())
    }
    fn until(&mut self, mut done: impl FnMut(&Self) -> bool) {
        until_in(30, || {
            pump(&mut self.e, self.clock.elapsed().as_millis() as u64);
            if let Some(run) = self.e.take_kit_run() {
                let raw = run.raw.unwrap_or(Value::Null);
                self.said.push(raw["failure"].to_string());
            }
            done(self)
        });
    }
    fn settles(&mut self) {
        self.until(|bed| {
            let s = bed.e.status();
            s.files.len() == 2 && s.files.iter().all(|f| f.current)
        });
    }
}

fn no_two_setups(name: &str, checks: &str, there: bool) {
    let mut bed = Bed::new(name, checks, there, true, 0);
    bed.until(|bed| bed.has("open"));
    let first = fs::read_to_string(bed.t.0.join("open")).unwrap();
    if checks.is_empty() {
        spec(&bed.t, "b.test.mjs", "fs.existsSync('.')");
    } else {
        assert!(bed.e.cancel_with(CancelCause::Yield).unwrap());
    }
    // The second setup goes through once it has begun.
    bed.until(|bed| fs::read_to_string(bed.t.0.join("open")).unwrap() != first);
    fs::remove_file(bed.t.0.join("gate")).unwrap();
    bed.settles();
    assert!(!bed.has("overlap"), "{:?}", bed.e.status());
    let loss = bed.e.control().last_loss.map(str::to_owned);
    assert_eq!(loss, None);
    bed.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_setup_that_goes_on_is_gone_before_the_next() {
    no_two_setups("setup-here", "", false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_setup_that_goes_on_is_gone_before_the_next_of_a_named_check() {
    no_two_setups("setup-named", SUITE, false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_setup_that_goes_on_is_gone_before_the_next_with_a_machine() {
    no_two_setups("setup-there", "", true);
}

/// `b` is cut while the runner's process answers nothing for `busy` ms.
fn cut_while_busy(name: &str, there: bool, busy: u32) -> Bed {
    let mut bed = Bed::new(name, "", there, false, busy);
    bed.until(|bed| bed.has("a"));
    // The worker says that `a` has ended a moment after its body.
    let since = Instant::now();
    bed.until(|_| since.elapsed() > Duration::from_millis(500));
    fs::write(bed.t.0.join("go"), "").unwrap();
    bed.until(|bed| bed.t.0.join("busy").exists());
    spec(&bed.t, "b.test.mjs", "");
    bed.settles();
    bed
}
fn what_ended_is_kept(name: &str, there: bool) {
    let bed = cut_while_busy(name, there, 3500);
    assert_eq!(bed.e.control().last_loss, None);
    assert_eq!(fs::read_to_string(bed.t.0.join("a")).unwrap(), "x");
    // The edit's reason, not that of a stop.
    assert!(
        bed.said[0].contains("run cancelled: an edit arrived"),
        "{:?}",
        bed.said
    );
    bed.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_ended_before_a_slow_cut_is_kept() {
    what_ended_is_kept("kept-here", false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_ended_before_a_slow_cut_is_kept_with_a_machine() {
    what_ended_is_kept("kept-there", true);
}
/// Nothing can be kept of it, and the status says why.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_runner_that_never_answers_with_a_machine() {
    let bed = cut_while_busy("never-there", true, 60_000);
    let loss = bed.e.control().last_loss.unwrap();
    assert!(
        loss.contains("did not end a run within 8 s of its cut"),
        "{loss}"
    );
    bed.e.shutdown().unwrap();
}
