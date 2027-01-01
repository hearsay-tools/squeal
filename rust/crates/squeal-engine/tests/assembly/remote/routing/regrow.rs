//! 032-525: the end of a routed run used to ask the lane for every walk again.
use super::*;

const FILES: usize = 8;

fn walks(t: &Scratch) -> usize {
    let calls = fs::read_to_string(t.0.join("calls")).unwrap();
    calls
        .lines()
        .filter(|l| l.ends_with("there closure"))
        .count()
}

fn all_run(e: &mut WorktreeEngine) {
    until(|| {
        pump(e, 0);
        let s = e.status();
        !s.running && s.files.len() == FILES && s.files.iter().all(|f| f.current)
    });
}

/// A lane whose first listing is done and whose files have all run once.
fn listed(t: &Scratch, more: &[(&str, Value)]) -> WorktreeEngine {
    let mut e = started(t, more);
    all_run(&mut e);
    e
}

fn started(t: &Scratch, more: &[(&str, Value)]) -> WorktreeEngine {
    let names: Vec<_> = (0..FILES).map(|n| format!("w{n}.test.mjs")).collect();
    for name in &names {
        t.write(name, "import test from 'node:test';test('works',()=>{})");
    }
    let files = Value::Array(names.iter().map(|n| n.as_str().into()).collect());
    let mut peer = squeal_json::Object::new();
    peer.insert("files", files);
    peer.insert("imports", true);
    peer.insert("trace", true);
    for (key, value) in more {
        peer.insert(*key, value.clone());
    }
    let e = setup(t, lane("box", "not-run"), peer.into());
    e.wake_remote(true).unwrap();
    e
}

/// 032-548. One at a time, every test file costs a round trip.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_lane_is_asked_for_many_walks_at_once() {
    let t = Scratch::new("many");
    let hold = t.0.join("hold-closure");
    fs::write(&hold, "").unwrap();
    let mut e = started(&t, &[]);
    until(|| {
        pump(&mut e, 0);
        let calls = fs::read_to_string(t.0.join("calls")).unwrap_or_default();
        calls.matches("held closure").count() == FILES
    });
    fs::remove_file(hold).unwrap();
    all_run(&mut e);
    e.shutdown().unwrap();
}

/// 032-548. The lane keeps its session and the walks it already answered.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_during_a_listing_on_a_lane_goes_on_from_its_walks() {
    let t = Scratch::new("second");
    let hold = t.0.join("hold-w5.test.mjs");
    fs::write(&hold, "").unwrap();
    let mut e = started(&t, &[("affected", array![])]);
    // The watcher's hints wait on the engine clock.
    let start = Instant::now();
    let step = |e: &mut WorktreeEngine| pump(e, start.elapsed().as_millis() as u64);
    until(|| {
        step(&mut e);
        fs::exists(t.0.join("calls")).unwrap() && walks(&t) == FILES
    });
    // The other answers are read while the edit waits to be seen.
    let revision = e.status().revision;
    t.write(
        "w7.test.mjs",
        "import test from 'node:test';test('works',()=>{});//",
    );
    until(|| {
        step(&mut e);
        e.status().revision > revision
    });
    fs::remove_file(hold).unwrap();
    until(|| {
        step(&mut e);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        e.control().ready
    });
    // The edited file's walk and the one that was open.
    assert_eq!(walks(&t), FILES + 2);
    let calls = fs::read_to_string(t.0.join("calls")).unwrap();
    assert_eq!(calls.lines().filter(|l| l.contains(" start ")).count(), 1);
    // Its walks say what the edit reaches (032-959). Only a lane that connects
    // asks, about no path.
    assert_eq!(calls.matches("there affected").count(), 1, "{calls}");
    e.shutdown().unwrap();
}

/// 032-1227. The lane had answered everything, and nobody had taken that yet.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_right_after_a_listing_on_a_lane_goes_on_from_its_walks() {
    let t = Scratch::new("answered");
    let hold = t.0.join("hold-w5.test.mjs");
    fs::write(&hold, "").unwrap();
    let mut e = started(&t, &[("affected", array![])]);
    until(|| {
        pump(&mut e, 0);
        fs::exists(t.0.join("calls")).unwrap() && walks(&t) == FILES
    });
    fs::remove_file(hold).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    t.write(
        "w7.test.mjs",
        "import test from 'node:test';test('works',()=>{});//",
    );
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        e.control().ready
    });
    assert_eq!(walks(&t), FILES + 1);
    e.shutdown().unwrap();
}

/// Run one file again. Return that run and the walks it asked for.
fn rerun(t: &Scratch, between: impl FnOnce()) -> (WorktreeEngine, ResultBatch, usize) {
    rerun_with(t, &[], between)
}

fn rerun_with(
    t: &Scratch,
    more: &[(&str, Value)],
    between: impl FnOnce(),
) -> (WorktreeEngine, ResultBatch, usize) {
    let mut e = listed(t, more);
    let one = e.status().files[0].file.clone();
    let before = walks(t);
    between();
    e.request_live_forced(&[one]).unwrap();
    let batch = result(&mut e, 0);
    let after = walks(t) - before;
    (e, batch, after)
}

/// Edit one file and let it run. Return the walks that took.
fn edit(t: &Scratch, more: &[(&str, Value)]) -> usize {
    let mut e = listed(t, more);
    let before = walks(t);
    let old = e.status().files[0].key.clone();
    t.write(
        "w0.test.mjs",
        "import test from 'node:test';test('works',()=>{});//",
    );
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        let s = e.status();
        s.files[0].key != old && !s.running && s.files.iter().all(|f| f.current)
    });
    e.shutdown().unwrap();
    walks(t) - before
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_on_a_lane_asks_for_the_walks_it_reached() {
    let t = Scratch::new("reached");
    // The edited file and the one that imports it, then the runs of w0 alone
    // or of both: a proof and a next key each.
    let walks = edit(
        &t,
        &[("graph", object! {"w0.test.mjs"=>array!["w3.test.mjs"]})],
    );
    assert!((4..=6).contains(&walks), "{walks}");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_lane_that_asks_for_a_new_listing_lists_everything() {
    let t = Scratch::new("relist");
    let walks = edit(&t, &[("relist", true.into())]);
    // Each once, and one more to prove the run.
    assert!(walks > FILES, "{walks}");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_finished_routed_run_asks_only_for_its_own_walks() {
    let t = Scratch::new("regrow");
    let (e, batch, walks) = rerun(&t, || {});
    assert_eq!(batch.files.len(), 1, "{batch:?}");
    assert_eq!(batch.files[0].decision, Decision::Accepted, "{batch:?}");
    // It proves the run. The file's key stands (032-1032).
    assert_eq!(walks, 1);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn another_configuration_on_the_lane_drops_every_walk() {
    let t = Scratch::new("resolved");
    let (e, _, walks) = rerun(&t, || {
        fs::write(t.0.join("resolved"), r#"{"alias":"moved"}"#).unwrap();
    });
    assert!(walks > FILES, "{walks}");
    e.shutdown().unwrap();
}

/// The walks of the first listing after a change that the lane says reaches
/// no test file. Later calls, from runs, do not count.
fn relisted(t: &Scratch, more: &[(&str, Value)], change: impl FnOnce(&std::path::Path)) {
    let mut peer = vec![("affected", array![])];
    peer.extend_from_slice(more);
    let mut e = listed(t, &peer);
    let calls = || fs::read_to_string(t.0.join("calls")).unwrap();
    let before = calls().len();
    change(&t.0.join("repo"));
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        let calls = calls();
        let walks = calls[before..]
            .lines()
            .skip_while(|l| !l.ends_with("there testFiles"))
            .skip(1)
            .skip_while(|l| !l.ends_with("there closure"))
            .take_while(|l| l.ends_with("there closure"));
        walks.count() == FILES
    });
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_test_file_that_comes_goes_or_moves_lists_everything() {
    relisted(&Scratch::new("added"), &[], |repo| {
        fs::copy(repo.join("w0.test.mjs"), repo.join("new.test.mjs")).unwrap();
    });
    relisted(&Scratch::new("deleted"), &[], |repo| {
        fs::remove_file(repo.join("w7.test.mjs")).unwrap();
    });
    relisted(&Scratch::new("renamed"), &[], |repo| {
        fs::rename(repo.join("w7.test.mjs"), repo.join("moved.test.mjs")).unwrap();
    });
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edited_runner_config_or_lockfile_lists_everything() {
    for name in [
        "node.config.json",
        "package.json",
        "pnpm-lock.yaml",
        "setup.ts",
    ] {
        let t = Scratch::new(name);
        t.write(name, "{}");
        // The runner reports what its configuration read, under any name.
        relisted(&t, &[("configFiles", array![name])], |repo| {
            fs::write(repo.join(name), "{ }").unwrap();
        });
    }
}

/// 032-559. A lane whose test files all list the folder `parts`.
fn globbing(t: &Scratch) -> Vec<(&'static str, Value)> {
    fs::create_dir(t.0.join("repo/parts")).unwrap();
    t.write("parts/one.mjs", "");
    t.write(".gitignore", "*.gen.mjs\n");
    let all = (0..FILES).map(|n| format!("w{n}.test.mjs").into());
    vec![("globs", Value::Array(all.collect()))]
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_walk_with_a_glob_is_not_asked_for_again() {
    let t = Scratch::new("globs");
    let mut peer = globbing(&t);
    peer.push(("graph", object! {"w0.test.mjs"=>array!["w3.test.mjs"]}));
    let walks = edit(&t, &peer);
    assert!((4..=6).contains(&walks), "{walks}");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_ignored_file_in_a_globbed_folder_asks_for_the_walks_that_list_it() {
    let t = Scratch::new("ignored");
    let mut peer = globbing(&t);
    let some = array!["w1.test.mjs", "w2.test.mjs"];
    peer[0].1 = some;
    peer.push(("affected", array![]));
    let mut e = listed(&t, &peer);
    let before = walks(&t);
    let old = e.status().files[1].key.clone();
    t.write("parts/a.gen.mjs", "");
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        let s = e.status();
        s.files[1].key != old && !s.running && s.files.iter().all(|f| f.current)
    });
    // One for the listing, then a proof and a next key for the run of each.
    let walks = walks(&t) - before;
    assert!((4..=6).contains(&walks), "{walks}");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_finished_run_keeps_the_other_walks_with_a_glob() {
    let t = Scratch::new("globrun");
    let peer = globbing(&t);
    let (e, batch, walks) = rerun_with(&t, &peer, || {});
    assert_eq!(batch.files[0].decision, Decision::Accepted, "{batch:?}");
    assert_eq!(walks, 1);
    e.shutdown().unwrap();
}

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

/// Each line of `../arm` is how the next `git status` goes wrong.
const GIT: &str = r#"#!/bin/sh
case " $* " in *' status '*)
  if [ -s 'DIR/arm' ]; then
    read -r how < 'DIR/arm'; /bin/sed 1d 'DIR/arm' > 'DIR/rest'; /bin/mv 'DIR/rest' 'DIR/arm'
    case $how in
    fail) echo 'fatal: unable to read the index' >&2; exit 128;;
    gone) echo "warning: could not open directory 'gone/': No such file or directory" >&2;;
    esac
  fi;;
esac
exec /usr/bin/git "$@"
"#;

impl Rest {
    fn new(name: &str) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let t = Scratch::new(name);
        let own = t.0.join("git");
        fs::write(&own, GIT.replace("DIR", t.0.to_str().unwrap())).unwrap();
        fs::set_permissions(&own, fs::Permissions::from_mode(0o755)).unwrap();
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

/// 032-1321. Git fails, or warns, in the look for a run that ended. That look is
/// made again, and what moved before it or meanwhile is found.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_moves_while_git_fails_in_the_look_for_a_run_is_still_looked_for() {
    let mut seen = vec![];
    for how in ["fail", "gone"] {
        for what in ["nothing", "edit", "HEAD", "meanwhile"] {
            let mut rest = Rest::new("rest-git");
            let gate = rest.open("none/0");
            fs::write(rest.t.0.join("arm"), format!("{how}\n").repeat(2)).unwrap();
            let edit = "import test from 'node:test';test('works',()=>{});//";
            match what {
                "nothing" => (),
                "edit" => rest.t.write("w5.test.mjs", edit),
                "HEAD" => commit(&rest.t),
                _ => {
                    fs::remove_file(&gate).unwrap();
                    let armed = rest.t.0.join("arm");
                    until(|| {
                        rest.now += 5;
                        rest.step();
                        fs::read_to_string(&armed).unwrap().lines().count() < 2
                    });
                    rest.t.write("w5.test.mjs", edit);
                }
            }
            if gate.exists() {
                rest.end(gate);
            }
            // The time goes on, for the pause before git is asked again.
            until(|| {
                rest.now += 5;
                let wrote = rest.step();
                let c = rest.e.control();
                !wrote && c.ready && !c.running && !c.look_failed
            });
            assert_eq!(fs::read_to_string(rest.t.0.join("arm")).unwrap(), "");
            let after = rest.ticks(8);
            let s = rest.e.status();
            assert_eq!((&s.last_loss, &s.problem), (&None, &None));
            assert!(s.files.iter().all(|f| f.current), "{how} {what}");
            rest.e.shutdown().unwrap();
            seen.push((how, what, after));
        }
    }
    println!("looks after git failed: {seen:?}");
    for (how, what, after) in seen {
        assert_eq!(after, [1, 3, 7], "{how} {what}");
    }
}

/// 032-1321. Nobody may open the folder that the missed name is in. That it
/// closes or opens ends the long pause. That it stays closed does not.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_folder_that_closes_or_opens_ends_the_pause_and_a_closed_one_keeps_it() {
    use std::os::unix::fs::PermissionsExt;
    let mut rest = Rest::new("rest-closed");
    let hidden = rest.t.0.join("repo/hidden");
    let mode = |mode| fs::set_permissions(&hidden, fs::Permissions::from_mode(mode)).unwrap();
    let gate = rest.open("hidden/needle");
    mode(0);
    rest.end(gate);
    let closed = (rest.ticks(8), rest.ticks(8));
    mode(0o755);
    std::thread::sleep(Duration::from_millis(50));
    let open = rest.ticks(8);
    println!("closed {closed:?} open {open:?}");
    rest.e.shutdown().unwrap();
    assert_eq!(closed.0, [1, 3, 7]);
    assert!(closed.1.len() <= 1, "{closed:?}");
    // The first of these is for the event.
    assert_eq!(open, [1, 2, 4, 8]);
}
