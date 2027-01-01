//! 032-1325: a pause between two looks that a run on a lane does not end.
//! Only on Linux: the watch of macOS never says that it told everything, so
//! every look is made there and no pause grows (`tells_all`).
#![cfg(target_os = "linux")]
use super::*;

/// 032-1325. A lane, long after the last change, with the looks at the tree
/// that found something or had to be written down.
struct Rest {
    t: Scratch,
    e: WorktreeEngine,
    now: u64,
    looks: usize,
    saved: usize,
}

fn commit(t: &Scratch) {
    let who = ["-c", "user.name=t", "-c", "user.email=t@example.org"];
    let commit = ["commit", "-q", "--allow-empty", "-m", "one"];
    crate::scratch::git(t, &["add", "."]);
    crate::scratch::git(t, &[&who[..], &commit[..]].concat());
}

impl Rest {
    fn new(name: &str) -> Self {
        let t = Scratch::new(name);
        // Vitest: a run of its files takes no slot, so its end lists at once.
        t.write(
            "squeal.config.json",
            r#"{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#,
        );
        t.write(".gitignore", "hidden/\n");
        fs::create_dir(t.0.join("repo/hidden")).unwrap();
        t.write("hidden/one", "");
        let e = listed(&t, &[]);
        let mut rest = Self {
            t,
            e,
            now: 0,
            looks: 0,
            saved: 0,
        };
        // Without a commit each look is made.
        commit(&rest.t);
        rest.ticks(1);
        let looks = rest.ticks(15);
        assert!((3..=4).contains(&looks.len()), "{looks:?}");
        rest
    }
    fn step(&mut self) -> bool {
        self.e.step(self.now, 1_000 + self.now as i64).unwrap();
        let Some((token, write)) = self.e.pending() else {
            return false;
        };
        self.looks += usize::from(matches!(write, Write::Revision(_)));
        self.saved += usize::from(matches!(write, Write::Results(_)));
        self.e.ack(token).unwrap();
        true
    }
    #[track_caller]
    fn settle(&mut self) {
        until(|| {
            let wrote = self.step();
            let c = self.e.control();
            !wrote && c.ready && !c.running
        });
    }
    /// Those of the next moments, 30 s apart, that had a look.
    #[track_caller]
    fn ticks(&mut self, most: usize) -> Vec<usize> {
        let looked = (1..=most).filter(|_| {
            let before = self.looks;
            self.now += 30_000;
            self.settle();
            self.looks > before
        });
        looked.collect()
    }
    /// The first file runs and reads `name`, which nobody asked for before.
    /// It goes on until the file that this returns goes.
    #[track_caller]
    fn open(&mut self, name: &str) -> std::path::PathBuf {
        let reads = object! {"w0.test.mjs"=>object!{"paths"=>array![name]}};
        fs::write(self.t.0.join("reads"), to_string(&reads)).unwrap();
        self.hold(|rest| {
            let file = rest.e.status().files[0].file.clone();
            rest.e.request_live_forced(&[file]).unwrap();
        })
    }
    /// The name gave the file another key, so it runs once more.
    #[track_caller]
    fn open_again(&mut self, gate: std::path::PathBuf) -> std::path::PathBuf {
        fs::remove_file(gate).unwrap();
        let looks = self.looks;
        until(|| {
            self.now += 5;
            self.step();
            self.looks > looks
        });
        self.hold(|_| ())
    }
    /// Until a run of the first file is open.
    #[track_caller]
    fn hold(&mut self, start: impl FnOnce(&mut Self)) -> std::path::PathBuf {
        let gate = self.t.0.join("hold-run-w0.test.mjs");
        fs::write(&gate, "").unwrap();
        let calls = self.t.0.join("calls");
        let opened = || {
            let calls = fs::read_to_string(&calls).unwrap();
            calls.matches("open w0").count()
        };
        let before = opened();
        start(self);
        until(|| {
            self.now += 5;
            self.step();
            opened() > before
        });
        gate
    }
    /// How many looks the end of that run takes.
    #[track_caller]
    fn end(&mut self, gate: std::path::PathBuf) -> usize {
        let (looks, saved) = (self.looks, self.saved);
        fs::remove_file(gate).unwrap();
        until(|| {
            self.now += 5;
            self.step();
            self.saved > saved
        });
        // Also those of the hints that come late.
        for _ in 0..20 {
            self.now += 25;
            for _ in 0..20 {
                self.step();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        self.looks - looks
    }
}

/// The name gives the file another key, so it runs twice, and each run is
/// followed by a listing. The second one has begun when its look comes: the one
/// that closes it is enough. A name that was never there is no news of the tree.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_name_that_a_run_on_a_lane_missed_takes_a_look_for_each_listing_and_no_pause() {
    let mut rest = Rest::new("rest-missed");
    let seen: Vec<_> = (0..3)
        .map(|n| {
            let gate = rest.open(&format!("none/{n}"));
            (rest.end(gate), rest.ticks(4))
        })
        .collect();
    assert_eq!(seen, [(2, vec![]), (2, vec![]), (2, vec![])]);
    rest.e.shutdown().unwrap();
}

/// More events than the watch can hold. Nothing is another file after it.
fn lose_events(t: &Scratch) {
    let most = fs::read_to_string("/proc/sys/fs/inotify/max_queued_events");
    let most: usize = most.map_or(0, |n| n.trim().parse().unwrap());
    let open = |name: &str| {
        let path = t.0.join("repo").join(name);
        let old = fs::metadata(&path).unwrap().modified().unwrap();
        (fs::File::options().write(true).open(path).unwrap(), old)
    };
    let files = [open("w6.test.mjs"), open("w7.test.mjs")];
    // The same event twice in a row counts once.
    for n in 0..=most {
        let (file, old) = &files[n % 2];
        file.set_modified(*old).unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_moves_while_a_run_on_a_lane_misses_a_name_is_still_looked_for() {
    still_looked_for(false);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_moves_while_that_file_runs_again_is_still_looked_for() {
    still_looked_for(true);
}

fn still_looked_for(again: bool) {
    let seen = ["edit", "file", "name", "HEAD", "loss"].map(|what| {
        let mut rest = Rest::new("rest-moved");
        let mut gate = rest.open("none/0");
        if again {
            gate = rest.open_again(gate);
        }
        let t = &rest.t;
        match what {
            "edit" => t.write(
                "w5.test.mjs",
                "import test from 'node:test';test('works',()=>{});//",
            ),
            "file" => t.write("new.txt", ""),
            // What the run asked for and did not find.
            "name" => {
                fs::create_dir(t.0.join("repo/none")).unwrap();
                t.write("none/0", "");
            }
            // No event tells of this one.
            "HEAD" => commit(t),
            _ => lose_events(t),
        }
        let looks = rest.end(gate);
        // It was found before the first of these: the pause began anew.
        let after = rest.ticks(8);
        rest.e.shutdown().unwrap();
        (what, looks, after)
    });
    println!("looks after a change: {seen:?}");
    for (what, _, after) in seen {
        assert_eq!(after, [1, 3, 7], "{what}");
    }
}

/// The run asked for the name before it was there, so no look knows it, and git
/// ignores the folder that it is in. Whatever stands there now came since.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_comes_at_a_missed_name_in_an_ignored_folder_ends_the_pause() {
    let seen = ["nothing", "file", "folder", "link", "pipe"].map(|what| {
        let mut rest = Rest::new("rest-came");
        let gate = rest.open("hidden/needle");
        let at = rest.t.0.join("repo/hidden/needle");
        match what {
            "nothing" => (),
            "file" => fs::write(at, "").unwrap(),
            "folder" => fs::create_dir(at).unwrap(),
            "link" => std::os::unix::fs::symlink("one", at).unwrap(),
            _ => {
                let made = std::process::Command::new("mkfifo").arg(at).status();
                assert!(made.unwrap().success());
            }
        }
        rest.end(gate);
        let after = rest.ticks(8);
        rest.e.shutdown().unwrap();
        (what, after)
    });
    println!("looks after something came: {seen:?}");
    for (what, after) in seen {
        let wanted: &[usize] = if what == "nothing" { &[] } else { &[1, 3, 7] };
        assert_eq!(after, wanted, "{what}");
    }
}
