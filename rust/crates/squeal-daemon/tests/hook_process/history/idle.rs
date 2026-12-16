//! 032-243: Claude asyncRewake across changes of owner. TS 0.1.811
//! claude-code/hooks/waiter.ts: only stderr carries the wake, exit 2.
use super::*;
use command::{Call, Sink};
use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};
use squeal_daemon::waiter_lock::{self, State as Lock};
use std::{
    io::{self, Read, Write},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[track_caller]
fn idle_barrier(done: impl FnMut() -> bool) {
    crate::poll::until(Instant::now() + Duration::from_secs(8), 5, done);
}

fn waiter(pair: &Pair<'_>, sink: Sink) -> Call {
    pair.native(0, ClaudeCode, "waiter", input(pair, "Stop"), sink)
}

#[track_caller]
fn silent(call: Call) {
    let out = call.finish();
    assert_eq!(
        (out.code, out.out.as_deref(), out.err.as_str()),
        (0, Some(""), "")
    );
}

fn state(pair: &Pair<'_>, pin: &Pin) -> Paid {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let row = consumers::candidates(tx, &pin.key().identity().worktree_id)?
            .into_iter()
            .find(|r| r.pin == *pin)
            .expect("lost original generation");
        assert_eq!(pin.harness(tx)?, ClaudeCode);
        assert!(context::owed(tx, pin)?.is_none());
        let revision = i64::from(row.last_delivered_at.is_some());
        assert_eq!(
            pin.read(tx, Slot::Revision)?.stored(),
            Some(&revision.into())
        );
        Ok(Paid {
            stamp: pin.turn_stamp(tx)?,
            idle: pin.turn(tx)?.idle,
            seen: row.last_seen_at,
            delivered: row.last_delivered_at,
        })
    })
    .unwrap()
}

fn at_stop(pair: &mut Pair<'_>) -> (Live, Pin, Paid) {
    let config = pair.roots[0].path.join("squeal.config.json");
    let original = fs::read_to_string(&config).unwrap();
    fs::write(
        config,
        original.replacen('{', r#"{"stop":{"waitMs":0},"#, 1),
    )
    .unwrap();
    let d = empty_start(pair);
    let resume = start(pair, "resume");
    let out = pair
        .native(0, ClaudeCode, "session-start", resume, Capture)
        .finish();
    assert_eq!((out.code, out.err.as_str()), (0, ""));
    assert_eq!(out.out.unwrap(), context("SessionStart", HEADER));
    silent(pair.native(
        0,
        ClaudeCode,
        "user-prompt-submit",
        input(pair, "UserPromptSubmit"),
        Capture,
    ));
    let pin = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        pair.key(0, "session", "main").resolve(tx)
    })
    .unwrap()
    .unwrap();
    // Keep the diagnostic's line and column. Gate the imported value itself
    // in the synthetic home, outside the watched root.
    let home = layout::home(&pair.roots[0]);
    fs::write(
        pair.roots[0].path.join("helper.mjs"),
        r#"
import fs from 'node:fs';
import { setTimeout } from 'node:timers/promises';
const dir = process.env.HOME;
fs.appendFileSync(dir+'/entered','x');
const limit = Date.now()+20000;
while (!fs.existsSync(dir+'/go')) {
  if (Date.now()>limit) throw Error('idle gate timeout');
  await setTimeout(10);
}
export default 'broken';
"#,
    )
    .unwrap();
    idle_barrier(|| home.join("entered").try_exists().unwrap());
    let running = pair.roots[0].until(&d.server, |v| v["files"][0]["phase"] == "running");
    silent(pair.native(0, ClaudeCode, "stop", input(pair, "Stop"), Capture));
    let before = state(pair, &pin);
    let idle = before.idle.as_ref().unwrap();
    assert_eq!(idle.revision, Some(1));
    assert_eq!(idle.files, ["app\0x.test.mjs"]);
    let key = running["files"][0]["key"].as_js_str().unwrap();
    assert_eq!(
        idle.keys.as_deref().unwrap(),
        [("app\0x.test.mjs".into(), Some(key.clone()))]
    );
    (d, pin, before)
}

fn pending(pair: &mut Pair<'_>) -> (Live, Pin, Paid) {
    let (d, pin, before) = at_stop(pair);
    let home = layout::home(&pair.roots[0]);
    fs::write(home.join("go"), "").unwrap();
    pair.produced(&d, 0, 1, 1);
    assert_eq!(fs::read(home.join("entered")).unwrap(), b"x");
    (d, pin, before)
}

fn accepted(pair: &Pair<'_>, pin: &Pin, before: &Paid) {
    let heard = state(pair, pin);
    assert!(heard.stamp != before.stamp && heard.idle.is_none());
    assert_eq!(heard.delivered, Some(heard.seen));
    told(pair, pin, Outcome::Fail);
    assert_eq!(lock(pair, pin), Lock::Free);
}

#[track_caller]
fn unpaid(pair: &Pair<'_>, pin: &Pin, before: &Paid) {
    let now = state(pair, pin);
    assert!(now.stamp == before.stamp);
    assert!(now.idle == before.idle);
    assert_eq!((now.seen, now.delivered), (before.seen, None));
}

fn unchanged(pair: &Pair<'_>, pin: &Pin, before: &Paid) {
    unpaid(pair, pin, before);
    told(pair, pin, Outcome::Pass);
}

// The launcher holds its writable claim until Ready. Only the original
// waiter opens a read-only launch descriptor between these two busy probes.
fn across_claim(pair: &Pair<'_>, sink: Sink) -> Call {
    use rustix::fs::inotify::{self, CreateFlags, ReadFlags, WatchFlags};
    let path = pair.scratch.launch_lock().unwrap();
    let claim = fs::File::open(&path).unwrap();
    let busy = || {
        assert!(matches!(
            claim.try_lock_shared(),
            Err(fs::TryLockError::WouldBlock)
        ));
        assert!(!pair.scratch.socket().unwrap().try_exists().unwrap());
    };
    busy();
    let fd = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK).unwrap();
    let wd = inotify::add_watch(&fd, path, WatchFlags::CLOSE_NOWRITE).unwrap();
    let call = waiter(pair, sink);
    let mut buffer = [std::mem::MaybeUninit::uninit(); 512];
    let mut events = inotify::Reader::new(&fd, &mut buffer);
    idle_barrier(|| match events.next() {
        Ok(e) => {
            assert_eq!(e.wd(), wd);
            assert!(e.events().contains(ReadFlags::CLOSE_NOWRITE));
            true
        }
        Err(rustix::io::Errno::AGAIN) => false,
        Err(e) => panic!("launch probe: {e}"),
    });
    busy();
    call
}

const WAKE: &str = "SQUEAL · 1 check changed (1 test) at revision 1
Revision 1 (changed helper.mjs). No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.

FAIL  [app] x.test.mjs > linked
      PASS -> FAIL, seen by Squeal's run at revision 1
      fixed diagnostic
      at x.test.mjs:26:33
      its imports include files changed here since this session started: helper.mjs

Full output: squeal why '[app] x.test.mjs > linked'";

fn relaunch(broken: bool) {
    fixture::with_clone(|pair| {
        let (old, pin, before) = at_stop(pair);
        pair.shutdown(old);
        budget(pair, 15_000);
        let home = layout::home(&pair.roots[0]);
        assert_eq!(fs::read(home.join("entered")).unwrap(), b"x");
        unpaid(pair, &pin, &before);
        let payload = inputs::session_start("peer", pair.roots[1].name(), "startup");
        let mut launch = pair.native(1, Codex, "session-start", payload, Broken);
        pair.launcher.wait(2, &mut launch);
        let mut first = across_claim(pair, if broken { BrokenStderr } else { Capture });
        assert_eq!(lock(pair, &pin), Lock::Held);
        silent(waiter(pair, Capture));
        first.assert_running();
        unpaid(pair, &pin, &before);
        pair.launcher.release();
        let out = launch.finish();
        assert_eq!((out.code, out.err), (0, String::new()));
        let d = pair.connect(2, 1);
        pair.produced(&d, 1, 0, 0);
        unpaid(pair, &pin, &before);
        let other = inputs::session_start("other", pair.roots[0].name(), "startup");
        lost_live(pair, 0, Codex, "session-start", other);
        pair.bind(&d, 0);
        idle_barrier(|| fs::read(home.join("entered")).unwrap() == b"xx");
        let running = pair.roots[0].until(&d.server, |v| v["files"][0]["phase"] == "running");
        let idle = before.idle.as_ref().unwrap();
        assert_eq!(
            running["files"][0]["key"].as_js_str(),
            idle.keys.as_ref().unwrap()[0].1.as_ref()
        );
        unpaid(pair, &pin, &before);
        first.assert_running();
        assert_eq!(lock(pair, &pin), Lock::Held);
        fs::write(home.join("go"), "").unwrap();
        pair.produced(&d, 0, 1, 1);
        assert_eq!(fs::read(home.join("entered")).unwrap(), b"xx");
        let out = first.finish();
        assert_eq!((out.code, out.out.as_deref()), (2, Some("")));
        if broken {
            unchanged(pair, &pin, &before);
            assert_eq!(lock(pair, &pin), Lock::Free);
        } else {
            assert_eq!(out.err, WAKE);
            accepted(pair, &pin, &before);
        }
        silent(pair.native(
            0,
            ClaudeCode,
            "session-end",
            input(pair, "SessionEnd"),
            Capture,
        ));
        assert_eq!(lock(pair, &pin), Lock::Absent);
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn idle_waiter_crosses_launch() {
    relaunch(false);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn broken_stderr_across_launch_keeps_the_wake() {
    relaunch(true);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn peer_rejection_keeps_the_wake() {
    fixture::with_clone(|pair| {
        let (d, pin, before) = pending(pair);
        without_engine(pair, d, true, |pair| {
            let lost = waiter(pair, BrokenStderr).finish();
            assert_eq!((lost.code, lost.out.as_deref()), (2, Some("")));
            unchanged(pair, &pin, &before);
            let wake = waiter(pair, Capture).finish();
            assert_eq!((wake.code, wake.out.as_deref()), (2, Some("")));
            assert_eq!(wake.err, failure(true));
            accepted(pair, &pin, &before);
        });
    });
}

fn budget(pair: &Pair<'_>, ms: u64) {
    // Change the hook option, not the environment bound to this root.
    let path = pair.launcher.path.with_file_name("settings-0");
    let mut settings = squeal_json::parse(&fs::read_to_string(&path).unwrap()).unwrap();
    let Value::Object(ref mut fields) = settings else {
        unreachable!()
    };
    fields.insert(
        "env",
        object! {
            "CLAUDE_CODE_SESSION_ATTENDED"=>"1", "SQUEAL_WAITER_TIMEOUT_MS"=>ms.to_string()
        },
    );
    fs::write(path, to_string(&settings)).unwrap();
}

fn lock(pair: &Pair<'_>, pin: &Pin) -> Lock {
    waiter_lock::state(pair.scratch, pin.key()).unwrap()
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn private_cutoff_precedes_the_touch_grace() {
    fixture::with_clone(|pair| {
        let (d, pin, before) = pending(pair);
        without_engine(pair, d, false, |pair| {
            // Contend only on 246's directory barrier. Do not take lifetime
            // or launch. Force selection past the news window, with a matching
            // failure already on disk. The extra 2 s are for Seen alone.
            let entry =
                fs::File::open(pair.scratch.lifetime_lock().unwrap().parent().unwrap()).unwrap();
            entry.try_lock().unwrap();
            let ms = 500;
            budget(pair, ms);
            let mut first = waiter(pair, Capture);
            idle_barrier(|| lock(pair, &pin) == Lock::Held);
            let held = Instant::now();
            idle_barrier(|| held.elapsed() >= Duration::from_millis(ms));
            first.assert_running();
            drop(entry);
            silent(first);
            let touched = state(pair, &pin);
            assert!(touched.seen > before.seen);
            assert!(touched.stamp == before.stamp && touched.idle == before.idle);
            assert_eq!(touched.delivered, None);
            told(pair, &pin, Outcome::Pass);
            assert_eq!(lock(pair, &pin), Lock::Free);
            budget(pair, 5000);
            let wake = waiter(pair, Broken).finish();
            assert_eq!(wake.code, 2);
            assert_eq!(wake.err, failure(false));
            accepted(pair, &pin, &touched);
        });
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn peer_trim_then_live_timeout() {
    peer_trim(false);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn changed_peer_policy_refuses_without_a_touch() {
    peer_trim(true);
}

fn peer_trim(change_policy: bool) {
    fixture::with_clone(|pair| {
        let (d, pin, before) = pending(pair);
        pair.roots[0].edit("good", "rekey");
        pair.produced(&d, 0, 2, 0);
        pair.unregister(&d, 0);
        let sibling = peer(pair, &d);
        let ms = 3000;
        budget(pair, ms);
        let started = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        let mut first = waiter(pair, Capture);
        // A committed trim, not time since spawn, proves admission on the peer.
        idle_barrier(|| state(pair, &pin).idle.unwrap().files.is_empty());
        let trimmed = state(pair, &pin);
        assert_eq!(trimmed.seen, before.seen);
        assert_eq!(lock(pair, &pin), Lock::Held);
        silent(waiter(pair, Capture));
        first.assert_running();
        assert_eq!(state(pair, &pin).seen, before.seen);
        if change_policy {
            // Replace the pinned policy after a real peer effect. Even the
            // empty-scope poll must refuse, not wait for a timeout touch.
            config(pair);
            silent(first);
            let refused = state(pair, &pin);
            assert_eq!(refused.seen, before.seen);
            assert!(refused.stamp == before.stamp && refused.idle == trimmed.idle);
            assert_eq!(refused.delivered, None);
            assert_eq!(pair.stats(&d)["roots"].as_array().unwrap().len(), 1);
        } else {
            let payload = object! {
                "session_id"=>"arriving", "hook_event_name"=>"SessionStart",
                "cwd"=>pair.roots[0].name(), "source"=>"startup"
            };
            lost_live(pair, 0, Codex, "session-start", payload);
            pair.bind(&d, 0);
            first.assert_running();
            silent(first);
            let after = state(pair, &pin);
            assert!(after.seen as u128 >= started.as_millis() + u128::from(ms));
            assert!(after.seen > before.seen && after.stamp == before.stamp);
            assert!(after.idle == trimmed.idle && after.delivered.is_none());
        }
        assert_eq!(lock(pair, &pin), Lock::Free);
        peer_intact(pair, &d, &sibling);
        pair.shutdown(d);
    });
}

// Leave one pipe page free. The first stream write fills its slot, so
// the CLI cannot write the tail or vote until we drain the pipe.
fn blocked(pair: &Pair<'_>) -> (std::process::Child, io::PipeReader, usize) {
    use rustix::fs::{OFlags, fcntl_setfl};
    let (code, page) = run(Command::new("/usr/bin/getconf").arg("PAGESIZE"), "");
    assert_eq!(code, 0);
    let page: usize = page.trim().parse().unwrap();
    let (mut reader, mut writer) = io::pipe().unwrap();
    fcntl_setfl(&writer, OFlags::NONBLOCK).unwrap();
    let padding = writer.write(&vec![0; 1 << 20]).unwrap();
    assert_eq!(
        writer.write(&[0]).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    reader.read_exact(&mut vec![0; page]).unwrap();
    let left = padding - page;
    fcntl_setfl(&writer, OFlags::empty()).unwrap();
    let mut cli = Command::new(command::DEV)
        .current_dir(&pair.roots[0].path)
        .env_clear()
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", layout::home(&pair.roots[0]))
        .env("TMPDIR", layout::home(&pair.roots[0]))
        .args(["hook", "--scratch"])
        .arg(pair.launcher.path.with_file_name("settings-0"))
        .args([ClaudeCode.name(), "waiter"])
        .stdin(Stdio::piped())
        .stderr(writer)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    cli.stdin
        .take()
        .unwrap()
        .write_all(to_string(&input(pair, "Stop")).as_bytes())
        .unwrap();
    (cli, reader, left)
}

fn held_vote(pair: &Pair<'_>, pin: &Pin, before: &Paid) {
    use rustix::io::ioctl_fionread;
    let expected = failure(false);
    let (mut cli, mut reader, left) = blocked(pair);
    idle_barrier(|| ioctl_fionread(&reader).unwrap() as usize > left);
    let first = ioctl_fionread(&reader).unwrap() as usize - left;
    assert!(first < expected.len());
    let witness = pair.scratch.socket().unwrap().with_extension("suspended");
    assert!(witness.try_exists().unwrap());
    assert_eq!(lock(pair, pin), Lock::Held);

    // Freeze only this CLI's verified private-pair child, never the clone or
    // a process group. Its verdict cannot settle while we consume stderr.
    let parent = Pid::from_raw(cli.id().try_into().unwrap()).unwrap();
    let list = fs::read_to_string(format!("/proc/{0}/task/{0}/children", cli.id())).unwrap();
    let child = Pid::from_raw(list.trim().parse().unwrap()).unwrap();
    let fd = pidfd_open(child, PidfdFlags::empty()).unwrap();
    children::host(child, parent, &fs::canonicalize(command::DEV).unwrap());
    pidfd_send_signal(&fd, Signal::STOP).unwrap();
    idle_barrier(|| {
        fs::read_to_string(children::process(child).join("status"))
            .unwrap()
            .contains("State:\tT")
    });
    reader.read_exact(&mut vec![0; left]).unwrap();
    // With a one-page pipe the first chunk itself must be drained too.
    let mut bytes = vec![0; expected.len()];
    reader.read_exact(&mut bytes[..first]).unwrap();
    idle_barrier(|| ioctl_fionread(&reader).unwrap() as usize == bytes.len() - first);
    reader.read_exact(&mut bytes[first..]).unwrap();
    assert_eq!(bytes, expected.as_bytes());
    silent(waiter(pair, Capture));
    assert!(witness.try_exists().unwrap());
    assert_eq!(lock(pair, pin), Lock::Held);
    unchanged(pair, pin, before);
    pidfd_send_signal(&fd, Signal::CONT).unwrap();
    idle_barrier(|| cli.try_wait().unwrap().is_some());
    let out = cli.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert_eq!(reader.read(&mut [0]).unwrap(), 0);
    assert!(!witness.try_exists().unwrap());
    accepted(pair, pin, before);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn private_lock_extends_through_the_vote() {
    fixture::with_clone(|pair| {
        let (d, pin, before) = pending(pair);
        without_engine(pair, d, false, |pair| held_vote(pair, &pin, &before));
    });
}
