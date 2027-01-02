//! 032-1321. Git that is too slow, refuses or warns once says nothing about the
//! runs and the runners. No result counts before a look that worked.
use super::scratch::{git, project, spec};
use super::*;
use std::os::unix::fs::PermissionsExt;

#[path = "git_fails/ignored.rs"]
mod ignored;
#[path = "git_fails/listed.rs"]
mod listed;
#[path = "git_fails/names.rs"]
mod names;
#[path = "git_fails/repeat.rs"]
mod repeat;

/// Each line of `../arm` disturbs one call of the git command that it names,
/// `<command> <how>`, or `any <how>`. The name of each call goes to `../calls`.
/// `meanwhile` runs the first file in `../meanwhile`, in the worktree. If there is
/// that folder, the names of each `check-ignore` are a line in `../asks`.
const GIT: &str = r#"#!/bin/sh
d='DIR'
[ "$1" = --git-dir=.git ] && what=$2 || what=$1
is() { [ "$1" = "$what" ] || [ "$1" = any ]; }
echo "$what" >> "$d/calls"
if [ "$what" = check-ignore ] && [ -d "$d/meanwhile" ]; then
  /bin/cat > "$d/asked"
  (/usr/bin/tr '\0' ' ' < "$d/asked"; echo) >> "$d/asks"
  exec < "$d/asked"
fi
how=
if [ -e "$d/always" ]; then
  read -r of how < "$d/always"
elif [ -s "$d/arm" ]; then
  read -r of how < "$d/arm"
  if is "$of"; then /usr/bin/sed 1d "$d/arm" > "$d/rest"; /bin/mv "$d/rest" "$d/arm"; fi
fi
[ -n "$how" ] && is "$of" || exec /usr/bin/git "$@"
case $how in
slow) /bin/sleep 5;;
fail) echo 'fatal: unable to read the index' >&2; exit 128;;
gone) echo "warning: could not open directory 'gone/': No such file or directory" >&2;;
meanwhile) next=$(/bin/ls "$d/meanwhile" | /usr/bin/head -n 1)
  (cd "$d/repo" && PATH=/usr/bin:/bin /bin/sh -e "$d/meanwhile/$next" < /dev/null) || echo "$next" >> "$d/broken"
  /bin/rm "$d/meanwhile/$next";;
away) /bin/mv "$d/repo/out" "$d/out";;
link) /bin/cat > "$d/asked"
  /bin/mkdir "$d/repo/out"; /bin/mv "$d/out/dir" "$d/repo/out/real"; /bin/ln -s real "$d/repo/out/dir"
  exec /usr/bin/git "$@" < "$d/asked";;
esac
exec /usr/bin/git "$@"
"#;

struct Bed {
    t: Scratch,
    e: WorktreeEngine,
    clock: Instant,
    /// How fast the time of the engine goes.
    fast: u32,
}
impl Bed {
    /// Its run of `a.test.mjs` waits at the gate.
    fn new(name: &str, there: bool) -> Self {
        let mut bed = Self::rests(name, there);
        bed.waits(1);
        bed
    }
    /// Everything has its result. A file that nothing reads is there too.
    fn rests(name: &str, there: bool) -> Self {
        let t = Scratch::new(name);
        project(&t, "out/\n", &["other.txt"], &["out/dir/x.txt"], "");
        // Git is asked for their names when the keys are made.
        t.write(
            "squeal.config.json",
            r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"inputs":["n.*"]}"#,
        );
        body(&t, 0);
        spec(&t, "b.test.mjs", "fs.readFileSync('out/dir/x.txt');");
        git(&t, &["add", "-A"]);
        let own = t.0.join("git");
        fs::write(&own, GIT.replace("DIR", t.0.to_str().unwrap())).unwrap();
        fs::set_permissions(&own, fs::Permissions::from_mode(0o755)).unwrap();
        // `slow` takes 5 s. A busy Mac can need more than 2 s for a call of its own.
        let limit = if cfg!(target_os = "macos") {
            "4000"
        } else {
            "2000"
        };
        fs::write(t.0.join("git-timeout"), limit).unwrap();
        let e = if there {
            missed_there::there(&t)
        } else {
            WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
        };
        let mut bed = Self {
            t,
            e,
            clock: Instant::now(),
            fast: 1,
        };
        until_in(30, || {
            bed.pump();
            let s = bed.e.status();
            s.files.len() == 2 && s.files.iter().all(|f| f.current) && !s.running
        });
        bed
    }
    fn waits(&mut self, n: u32) {
        let entered = self.t.0.join("entered");
        let _ = fs::remove_file(&entered);
        fs::write(self.t.0.join("gate"), "").unwrap();
        body(&self.t, n);
        until(|| {
            let ended = self.pump();
            assert!(ended.is_none(), "{ended:?}");
            entered.exists()
        });
    }
    fn opens(&self) {
        fs::remove_file(self.t.0.join("gate")).unwrap();
    }
    fn pump(&mut self) -> Option<ResultBatch> {
        pump(
            &mut self.e,
            (self.clock.elapsed() * self.fast).as_millis() as u64,
        )
    }
    fn arm(&self, lines: &str) {
        let _ = fs::remove_file(self.t.0.join("calls"));
        fs::write(self.t.0.join("arm"), lines).unwrap();
    }
    fn disturbed(&self) -> bool {
        fs::read(self.t.0.join("arm")).unwrap().is_empty()
    }
    fn calls(&self, what: &str) -> usize {
        let calls = fs::read_to_string(self.t.0.join("calls")).unwrap_or_default();
        calls.lines().filter(|l| *l == what).count()
    }
    fn result(&mut self) -> ResultBatch {
        let mut batch = None;
        until(|| {
            batch = self.pump();
            batch.is_some()
        });
        batch.unwrap()
    }
    /// The run goes on to its end, and its result counts.
    fn keeps(&mut self, run: Option<String>, hosts: &[i64], what: &str) {
        assert_eq!(self.e.active_tier().map(|t| format!("{:?}", t.id)), run);
        self.opens();
        self.ends_well(hosts, what);
    }
    fn ends_well(&mut self, hosts: &[i64], what: &str) {
        let batch = self.result();
        assert_eq!(batch.end, End::Completed, "{what} {batch:?}");
        assert_eq!(batch.files[0].decision, Decision::Accepted, "{what}");
        let s = self.e.status();
        assert_eq!((s.last_loss, s.problem), (None, None), "{what}");
        assert_eq!(s.hosts, hosts, "{what}");
    }
    fn run(&self) -> Option<String> {
        self.e.active_tier().map(|t| format!("{:?}", t.id))
    }
}
/// `a.test.mjs`. It waits outside of the tree, which is another one there.
fn body(t: &Scratch, n: u32) {
    let dir = t.0.display();
    spec(
        t,
        "a.test.mjs",
        &format!(
            "fs.writeFileSync('{dir}/entered','');while(fs.existsSync('{dir}/gate'))await new Promise(r=>setTimeout(r,10));/*{n}*/"
        ),
    );
}

fn one_call(there: bool) {
    let mut lost = vec![];
    for how in ["slow", "fail", "gone"] {
        // The machine has no part in the look.
        let calls = ["status", "ls-files"];
        for call in &calls[..if there { 1 } else { 2 }] {
            let what = format!("{call} {how}");
            let mut bed = Bed::new(&format!("git-{call}-{how}"), there);
            let (run, hosts) = (bed.run(), bed.e.status().hosts);
            bed.arm(&format!("{what}\n"));
            // A new file, so that git is asked for the names as well.
            bed.t.write("new.txt", "");
            bed.e.reconcile();
            until(|| {
                let ended = bed.pump();
                assert!(ended.is_none() || bed.e.status().last_loss.is_some());
                ended.is_some() || bed.disturbed() && bed.e.control().ready
            });
            if let Some(why) = bed.e.status().last_loss {
                println!("lost: {what}: {why}");
                lost.push(what);
            } else {
                bed.keeps(run, &hosts, &what);
                let id = bed.e.ledger().paths().lookup(b"new.txt").unwrap();
                assert!(bed.e.ledger().record(id).is_some(), "{what}");
            }
            let _ = fs::remove_file(bed.t.0.join("gate"));
            bed.e.shutdown().unwrap();
        }
    }
    assert!(lost.is_empty(), "{lost:?}");
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn one_call_that_fails_drops_no_run() {
    one_call(false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn one_call_that_fails_drops_no_run_there() {
    one_call(true);
}

/// The build makes the folder anew, now with a link, between the walk of the
/// look and the question which of its files git ignores.
fn link_comes(there: bool) {
    let mut bed = Bed::new("git-link", there);
    let (run, hosts) = (bed.run(), bed.e.status().hosts);
    bed.arm("status away\ncheck-ignore link\n");
    bed.e.reconcile();
    until(|| {
        bed.pump();
        assert_eq!(bed.e.status().last_loss, None);
        bed.disturbed() && bed.e.control().ready
    });
    let asked = fs::read_to_string(bed.t.0.join("asked")).unwrap();
    assert!(asked.contains("./out/dir/x.txt"), "{asked}");
    bed.keeps(run, &hosts, "link");
    bed.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_link_that_comes_before_git_is_asked_drops_no_run() {
    link_comes(false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_link_that_comes_before_git_is_asked_drops_no_run_there() {
    link_comes(true);
}

/// The first call after the run ended fails, the second, and so on until none is
/// left before its result: that is the look which judges the run too.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn no_failed_look_before_a_result_drops_the_run() {
    let mut bed = Bed::rests("git-last", false);
    let hosts = bed.e.status().hosts;
    let mut disturbed = 0;
    for n in 1..60 {
        bed.waits(n);
        bed.arm(&format!("{}any fail\n", "any ok\n".repeat(n as usize - 1)));
        bed.opens();
        bed.ends_well(&hosts, &format!("call {n}"));
        if !bed.disturbed() {
            break;
        }
        disturbed += 1;
        bed.arm("");
    }
    println!("{disturbed} calls of git before a result");
    assert!((2..59).contains(&disturbed), "{disturbed}");
    bed.e.shutdown().unwrap();
}

/// The names of `inputs` are asked for when the keys are made, beside a run.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn git_that_fails_while_keys_are_made_drops_no_run() {
    let mut bed = Bed::rests("git-keys", false);
    let hosts = bed.e.status().hosts;
    // With an untracked repository no answer is kept, so each look and each key
    // step asks. Elsewhere the key step takes the names of the look (032-1357).
    let other = bed.t.0.join("repo/other");
    fs::create_dir(&other).unwrap();
    git(&bed.t, &["init", "-q", "other"]);
    fs::write(other.join("file"), "").unwrap();
    for n in 1..=3 {
        bed.waits(n);
        let run = bed.run();
        bed.arm("ls-files ok\nls-files fail\n");
        spec(
            &bed.t,
            "b.test.mjs",
            &format!("fs.readFileSync('out/dir/x.txt');/*{n}*/"),
        );
        let key = |e: &WorktreeEngine| e.status().files.last().unwrap().key.clone();
        let old = key(&bed.e);
        until(|| {
            assert!(bed.pump().is_none());
            assert_eq!(bed.e.status().last_loss, None);
            key(&bed.e) != old && bed.e.control().ready
        });
        assert!(bed.disturbed());
        assert!(bed.calls("ls-files") >= 3);
        bed.keeps(run, &hosts, &format!("edit {n}"));
        bed.ends_well(&hosts, "b");
    }
    bed.e.shutdown().unwrap();
}

/// An input that changes while git is silent is never lost, not even when it
/// changes back: the run that did not see it gives no pass.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_while_git_fails_bars_the_result() {
    for undone in [false, true] {
        let mut bed = Bed::new(&format!("git-edit-{undone}"), false);
        let old = bed.e.status().files[0].key.clone();
        bed.arm(&"status fail\n".repeat(3));
        body(&bed.t, 2);
        if undone {
            let start = Instant::now();
            until(|| {
                bed.pump();
                start.elapsed() > Duration::from_millis(200)
            });
            body(&bed.t, 1);
        }
        bed.opens();
        let batch = bed.result();
        assert!(bed.disturbed());
        assert_ne!(batch.files[0].decision, Decision::Accepted, "{batch:?}");
        let batch = bed.result();
        assert_eq!(batch.files[0].decision, Decision::Accepted, "{batch:?}");
        assert_eq!(bed.e.status().files[0].key == old, undone);
        assert_eq!(bed.e.status().last_loss, None);
        bed.e.shutdown().unwrap();
    }
}

/// Git that stays broken: the runs wait a bounded time and few calls, nothing
/// they say counts, and the engine names git's reason. Then all goes on.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn git_that_stays_broken_ends_the_wait_with_its_reason() {
    let mut bed = Bed::new("git-broken", false);
    bed.arm("");
    fs::write(bed.t.0.join("always"), "status fail\n").unwrap();
    bed.fast = 20;
    bed.e.reconcile();
    bed.opens();
    let start = bed.clock.elapsed();
    let mut blind = false;
    let batch = loop {
        let batch = bed.pump();
        blind |= bed.e.control().look_failed && bed.e.status().last_loss.is_none();
        if let Some(batch) = batch {
            break batch;
        }
        assert!(bed.clock.elapsed() < start + Duration::from_secs(12));
        std::thread::sleep(Duration::from_millis(4));
    };
    assert!(blind, "it says that it cannot look before it gives up");
    assert_eq!(batch.end, End::Lost);
    let calls = bed.calls("status");
    println!("{calls} calls");
    assert!((6..=16).contains(&calls), "{calls}");
    let s = bed.e.status();
    let why = "git status in ";
    assert!(s.last_loss.unwrap().starts_with(why));
    assert!(s.problem.unwrap().contains("unable to read the index"));
    fs::remove_file(bed.t.0.join("always")).unwrap();
    until(|| {
        bed.pump();
        let s = bed.e.status();
        s.problem.is_none() && s.files.len() == 2 && s.files.iter().all(|f| f.current)
    });
    bed.e.shutdown().unwrap();
}

/// Folders come and go all the time, so that git warns at every call. The look
/// ends all the same, and what it finds is right.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn folders_that_come_and_go_hold_nothing_up() {
    // Or git warns of a folder that it may not open as well, in the same call.
    for (call, shut) in [("status", false), ("ls-files", false), ("status", true)] {
        let mut bed = Bed::new(&format!("git-churn-{call}-{shut}"), false);
        let mode = |bed: &Bed, mode| {
            let dir = bed.t.0.join("repo/shut");
            fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
        };
        if shut {
            fs::create_dir(bed.t.0.join("repo/shut")).unwrap();
            bed.t.write("shut/in.txt", "");
            mode(&bed, 0);
        }
        let hosts = bed.e.status().hosts;
        bed.arm("");
        fs::write(bed.t.0.join("always"), format!("{call} gone\n")).unwrap();
        bed.t.write("new.txt", "");
        bed.e.reconcile();
        bed.opens();
        let start = Instant::now();
        bed.ends_well(&hosts, call);
        assert!(start.elapsed() < Duration::from_secs(3));
        // An edit gets its result meanwhile, and a file its place.
        bed.t.write("later.txt", "");
        body(&bed.t, 7);
        let start = Instant::now();
        bed.ends_well(&hosts, call);
        assert!(start.elapsed() < Duration::from_secs(5));
        for name in ["new.txt", "later.txt"] {
            let id = bed.e.ledger().paths().lookup(name.as_bytes()).unwrap();
            assert!(bed.e.ledger().record(id).is_some(), "{name}");
        }
        // At rest git is not asked again and again.
        until(|| {
            bed.pump();
            bed.e.control().ready && !bed.e.status().running
        });
        let before = bed.calls("status");
        let start = Instant::now();
        until(|| {
            bed.pump();
            start.elapsed() > Duration::from_secs(3)
        });
        let more = bed.calls("status") - before;
        println!("{call}: {more} calls of git status in 3 s at rest");
        // On a Mac the watcher tells an older change late, for one more look.
        assert!(more <= 6, "{more}");
        let said = bed.e.take_remarks();
        let said = said.iter().filter(|s| s.contains("folder shut/")).count();
        assert_eq!(said, usize::from(shut));
        if shut {
            mode(&bed, 0o755);
            until(|| {
                bed.pump();
                let e = &bed.e;
                let id = e.ledger().paths().lookup(b"shut/in.txt");
                id.is_some_and(|id| e.ledger().record(id).is_some())
            });
        }
        bed.e.shutdown().unwrap();
    }
}
