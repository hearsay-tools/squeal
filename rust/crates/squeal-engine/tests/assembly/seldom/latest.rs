//! 032-1284: no change waits longer than five minutes, wherever between two
//! ticks the last run ended.
use super::*;
use std::io::{BufRead, BufReader, Write as _};
use std::process::{Child, Stdio};

/// Has the module open for writing in its memory, so no event tells of it.
struct Map(Child);

impl Map {
    fn new(t: &Scratch) -> Self {
        let code = "import mmap,sys\n\
                    f=open(sys.argv[1],'r+b');m=mmap.mmap(f.fileno(),0);print('open')\n\
                    input();m[15:16]=b'2';m.flush();print('written');input()";
        let mut c = Command::new("python3");
        c.args(["-u", "-c", code]).arg(t.0.join("repo/n.mjs"));
        c.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut map = Self(c.spawn().unwrap());
        map.says("open");
        map
    }
    #[track_caller]
    fn says(&mut self, wanted: &str) {
        let mut line = String::new();
        let out = self.0.stdout.as_mut().unwrap();
        BufReader::with_capacity(1, out)
            .read_line(&mut line)
            .unwrap();
        assert_eq!(line.trim(), wanted);
    }
    fn write(&mut self) {
        writeln!(self.0.stdin.as_mut().unwrap()).unwrap();
        self.says("written");
    }
}

impl Drop for Map {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_change_after_a_run_is_seen_within_five_minutes() {
    let mut seen = vec![];
    // Of the run, after a tick.
    for start in [1_000, 8_000, 16_000, 24_000, 29_000] {
        let t = Scratch::new("latest");
        let mut map = Map::new(&t);
        commit(&t);
        let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let mut idle = Idle {
            t,
            e,
            now: 0,
            ahead: 1_000,
            grants: 0,
            looks: 0,
        };
        idle.settle();
        idle.sleep();
        idle.now += start;
        idle.run();
        idle.ends(&Outcome::Pass);
        let (end, revision) = (idle.now, idle.e.ledger().number());
        map.write();
        until(|| {
            idle.now = idle.e.kit_watch_due().max(idle.now + 1);
            idle.settle()
        });
        seen.push((start, idle.now - end));
        assert!(idle.e.ledger().number() > revision);
        idle.grants = usize::MAX;
        until(|| {
            idle.now += 25;
            idle.settle();
            idle.e.status().files[0].current
        });
        idle.ends(&Outcome::Fail);
        idle.e.shutdown().unwrap();
    }
    println!("seen after a run: {seen:?}");
    for (start, after) in seen {
        // Not much earlier either: each look costs.
        assert!((280_000..=300_000).contains(&after), "{start}: {after}");
    }
}

/// A run that has read something new is listed before a look judges it. The one
/// before that listing is left out only if the next tick is still in time.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_listing_after_an_old_look_begins_with_a_new_one() {
    let mut seen = vec![];
    for ticks in [7, 9] {
        let mut idle = Idle::held(Scratch::new("old-look"), GATED, true);
        idle.run();
        idle.sleep();
        let last = idle.now;
        assert_eq!((0..ticks).filter(|_| idle.tick()).count(), 0);
        let looks = idle.looks_after_run(|_| ());
        // Else a regular look can be one of them.
        assert!(idle.now - last < 300_000, "{}", idle.now - last);
        seen.push((ticks, looks));
        idle.e.shutdown().unwrap();
    }
    println!("looks for a listing, ticks after the last one: {seen:?}");
    assert_eq!(seen, [(7, 1), (9, 2)]);
}
