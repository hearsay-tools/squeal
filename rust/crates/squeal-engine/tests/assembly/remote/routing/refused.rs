//! 032-1282: a machine that takes nothing from this worktree costs no looks at
//! the tree while nothing changes. An edit, an install, a request or the time of
//! the lane's own next try ends the pause as soon as before.
use super::*;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};

struct Rest {
    t: Scratch,
    e: WorktreeEngine,
    /// The lane's clock goes with the engine's.
    clock: Arc<AtomicI64>,
    now: u64,
}

/// `git` that writes down each of its calls.
fn counted(t: &Scratch) -> PathBuf {
    let git = t.0.join("git");
    let calls = t.0.join("git-calls");
    let body = format!(
        "echo \" $* \" >> '{}'\nexec /usr/bin/git \"$@\"",
        calls.display()
    );
    script(&git, &body);
    git
}

impl Rest {
    fn alone(t: Scratch, e: WorktreeEngine, clock: Arc<AtomicI64>) -> Self {
        Self {
            t,
            e,
            clock,
            now: 0,
        }
    }
    fn on(t: Scratch, entry: Value, pools: Value) -> Self {
        let config = t.0.join(".config/squeal");
        fs::create_dir_all(&config).unwrap();
        let settings = object! {
            "repositories"=>object!{t.0.join("repo").to_str().unwrap()=>entry}, "pools"=>pools
        };
        fs::write(config.join("pools.json"), to_string(&settings)).unwrap();
        let clock = Arc::new(AtomicI64::new(0));
        let theirs = clock.clone();
        let reg = t.reg_with(counted(&t));
        let e = with_peer(&t, single(), None, reg, |o| {
            o.now = Arc::new(move || theirs.load(SeqCst));
        });
        e.remote().unwrap().wake();
        Self::alone(t, e, clock)
    }
    fn lane(t: Scratch, target: &str) -> Self {
        Self::on(t, lane(target, "not-run"), object! {})
    }
    /// Only the tests of pytest are for `target`. The others are listed here.
    fn beside(t: Scratch, target: &str) -> Self {
        t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
        t.write("test_sample.py", "def test_case(): assert True\n");
        let Value::Object(mut entry) = lane(target, "not-run") else {
            unreachable!()
        };
        entry.insert("runners", array!["pytest"]);
        Self::on(t, entry.into(), object! {})
    }
    /// A machine from a provider, whose hooks fail once `$HOME/down` exists.
    fn pool(t: Scratch, when_full: &str) -> Self {
        let provider = t.0.join("provider");
        script(
            &provider,
            r#"echo "$1" >> "$HOME/ops"; [ -e "$HOME/down" ] && exit 1
if [ "$1" = acquire ]; then echo '{"v":1,"id":"one","destination":"box"}'; fi"#,
        );
        let hook = |op: &str| array![provider.to_str().unwrap(), op];
        let pool = object! {
            "provider"=>"command", "providerConfig"=>object! {
                "acquire"=>hook("acquire"), "wake"=>hook("wake"), "release"=>hook("release")
            },
            "maxLeases"=>1, "runners"=>"all", "lanes"=>"all", "planning"=>"remote",
            "whenLost"=>"not-run", "environmentMode"=>"remote-key",
            "diskCheck"=>object!{"enabled"=>false}
        };
        let entry = object! {"stack"=>array!["guests"],"whenFull"=>when_full};
        Self::on(t, entry, object! {"guests"=>pool})
    }

    /// All that there is to do at this moment. When the engine wants to go on.
    #[track_caller]
    fn settle(&mut self) -> u64 {
        self.clock.store(self.now as i64, SeqCst);
        let mut next = 0;
        until(|| {
            next = self.e.step(self.now, 1000 + self.now as i64).unwrap();
            if let Some((token, _)) = self.e.pending() {
                self.e.ack(token).unwrap();
                return false;
            }
            // A run out there says itself when it ends (032-1285).
            next > self.now + 5 && self.e.active_tier().is_none()
        });
        next
    }
    /// The first moment, not after `end`, at which it is so.
    #[track_caller]
    fn first(&mut self, end: u64, so: impl Fn(&Self) -> bool) -> Option<u64> {
        loop {
            let next = self.settle();
            if so(self) {
                return Some(self.now);
            }
            if self.now >= end {
                return None;
            }
            self.now = next.min(self.now + 1000).min(end);
        }
    }
    #[track_caller]
    fn rest(&mut self, end: u64) {
        assert!(self.first(end, |_| false).is_none());
    }
    fn looks(&self) -> usize {
        let calls = fs::read_to_string(self.t.0.join("git-calls")).unwrap();
        calls.lines().filter(|l| l.contains(" status ")).count()
    }
    fn is_current(&self) -> bool {
        let files = self.e.status().files;
        !files.is_empty() && files.iter().all(|f| f.current)
    }
}

/// A lane tries at 0, 30, 90 and 210 s. Between them only the time passes.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_standing_refusal_does_not_look_at_the_tree_again_and_again() {
    let none = |name: &str, when_full: &str| {
        let t = Scratch::new(name);
        fs::write(t.0.join("down"), "").unwrap();
        Rest::pool(t, when_full)
    };
    // It had a machine, and nothing wakes that one any more.
    let t = Scratch::new("no-wake");
    script(
        &t.0.join("delay"),
        r#"while IFS= read -r line; do
  if [ -f down ]; then : > fail-pass; exit 255; fi
  printf '%s\n' "$line"
done"#,
    );
    let mut wake = Rest::pool(t, "not-run");
    wake.rest(1_000);
    assert!(wake.is_current());
    fs::write(wake.t.0.join("down"), "").unwrap();
    wake.t.write("a.test.mjs", "export default 2;");
    wake.e.reconcile();
    let here = Scratch::new("here");
    let reg = here.reg_cli(counted(&here), "/no/squeal.mjs".into());
    let e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let beside = Scratch::new("beside");
    let kinds = [
        ("refused", Rest::lane(Scratch::new("refused"), "refused")),
        ("offline", Rest::lane(Scratch::new("offline"), "down")),
        ("wake refused", wake),
        ("no machine", none("none", "not-run")),
        ("waits for one", none("waits", "wait")),
        ("fails here", Rest::alone(here, e, Arc::default())),
        ("beside", Rest::beside(beside, "refused")),
    ];
    let mut seen = vec![];
    for (kind, mut w) in kinds {
        w.rest(100_000);
        let before = w.looks();
        w.rest(120_000);
        let short = w.looks() - before;
        w.rest(200_000);
        seen.push((kind, before, short, w.looks() - before));
        let hooks = fs::read_to_string(w.t.0.join("ops")).unwrap_or_default();
        assert_eq!(hooks.contains("wake"), kind == "wake refused", "{kind}");
        w.e.shutdown().unwrap();
    }
    // Every 30 s as anywhere else, or at most two for one such moment.
    let calm = |&(_, _, short, long): &(&str, usize, usize, usize)| short <= 2 && long <= 5;
    assert!(seen.iter().all(calm), "{seen:?}");
}

/// This clock runs ahead of the real one, and macOS tells of a file later.
fn arrive() {
    if cfg!(target_os = "macos") {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

fn refused(t: Scratch) -> Rest {
    let w = standing(t, "refuse-pass");
    assert!(w.e.failed_runners()[0].reason.contains("refused"));
    w
}

/// Beside a machine that takes nothing since the start.
fn standing(t: Scratch, how: &str) -> Rest {
    fs::write(t.0.join(how), "").unwrap();
    let mut w = Rest::lane(t, "box");
    w.rest(100_000);
    assert!(!w.is_current());
    w
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_end_of_a_refusal_is_seen_at_the_next_try() {
    let mut w = refused(Scratch::new("refused"));
    w.rest(195_000);
    fs::remove_file(w.t.0.join("refuse-pass")).unwrap();
    let at = w.first(230_000, Rest::is_current);
    let at = at.unwrap_or_else(|| panic!("{:?}", w.e.status()));
    assert!((210_000..=211_100).contains(&at), "{at}");
    assert!(w.e.failed_runners().is_empty());
    w.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_or_a_request_ends_the_pause_of_a_refusal() {
    let mut w = refused(Scratch::new("refused"));
    let looks = w.looks();
    let revision = w.e.control().revision;
    w.t.write("n.mjs", "export default 2;");
    arrive();
    let at = w.first(110_000, |w| w.e.control().revision > revision);
    assert!(at.is_some_and(|at| at <= 101_000), "{at:?}");
    assert!(w.looks() > looks);
    w.rest(130_000);
    let failures = w.e.listing_failures();
    w.e.retry_failed();
    let at = w.first(140_000, |w| w.e.listing_failures() > failures);
    assert!(at.is_some_and(|at| at <= 131_000), "{at:?}");
    w.e.shutdown().unwrap();
}

/// It makes new lanes, which do not wait for the time of the old one. The machine
/// here has no packages, so it refuses these too, but only after it was asked.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_install_ends_the_pause_of_a_refusal() {
    const LOCK: &str = "node_modules/.package-lock.json";
    let t = Scratch::new("install");
    t.write("package.json", r#"{"dependencies":{"x":"1"}}"#);
    fs::create_dir_all(t.0.join("repo/node_modules/x")).unwrap();
    t.write("node_modules/x/package.json", "{}");
    t.write(LOCK, "{}");
    let mut w = refused(t);
    fs::remove_file(w.t.0.join("refuse-pass")).unwrap();
    w.rest(120_000);
    assert!(!w.t.0.join("calls").exists());
    w.t.write(LOCK, r#"{"lockfileVersion":3}"#);
    arrive();
    let at = w.first(150_000, |w| w.t.0.join("calls").exists());
    assert!(at.is_some_and(|at| at <= 122_000), "{at:?}");
    w.e.shutdown().unwrap();
}

/// The lane itself would try again at 210 s. One that refused has answered.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn who_waits_asks_only_a_machine_that_was_not_reached() {
    for (file, asks) in [("fail-pass", true), ("refuse-pass", false)] {
        let mut w = standing(Scratch::new("waits"), file);
        fs::remove_file(w.t.0.join(file)).unwrap();
        w.e.reach_lost();
        let at = w.first(130_000, |w| w.e.failed_runners().is_empty());
        assert_eq!(at.is_some_and(|at| at <= 101_000), asks, "{file} {at:?}");
        w.e.shutdown().unwrap();
    }
}

/// Each asks once. The lane tries by itself at 30 s, and an edit that comes
/// before is told then: a wait in vain must not put that off.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn waits_in_vain_leave_the_next_try_where_it_was() {
    let mut seen = vec![];
    for (beside, waits) in [(false, 0), (false, 1), (false, 4), (true, 1), (true, 4)] {
        let t = Scratch::new("in-vain");
        fs::write(t.0.join("no-ssh"), "").unwrap();
        let mut w = match beside {
            true => Rest::beside(t, "box"),
            false => Rest::lane(t, "box"),
        };
        let tries = |w: &Rest| {
            let calls = fs::read_to_string(w.t.0.join("ssh-tries")).unwrap();
            calls.lines().count()
        };
        w.rest(16_000);
        assert_eq!(tries(&w), 1);
        for n in 1..=waits {
            w.e.reach_lost();
            // The lane has a thread of its own for it.
            until(|| w.e.remote().unwrap().summary().contains("unreachable"));
            assert_eq!(tries(&w), 1 + n as usize, "{beside}");
            w.rest(16_000 + 200 * n);
        }
        w.rest(17_000);
        let before = tries(&w);
        fs::remove_file(w.t.0.join("no-ssh")).unwrap();
        w.t.write("n.mjs", "export default 2;");
        arrive();
        let asked = w.first(100_000, |w| tries(w) > before);
        let told = match beside {
            true => asked,
            false => w.first(100_000, Rest::is_current),
        };
        seen.push((beside, waits, before, asked, told));
        w.e.shutdown().unwrap();
    }
    println!("beside, waits, tries, asked at, told at: {seen:?}");
    for (beside, waits, tries, asked, told) in seen {
        assert_eq!(tries, 1 + waits as usize);
        let soon = |at: Option<u64>| at.is_some_and(|at| (30_000..=31_100).contains(&at));
        assert!(soon(asked) && soon(told), "{beside} {waits}");
    }
}
