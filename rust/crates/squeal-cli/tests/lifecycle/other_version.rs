//! 032-597: the clone's daemon is of another Squeal version, from a second
//! installation. A stop reaches it in its own version. A start and a session
//! start say so and replace nothing.
use super::{
    leaving::{Owner, STATS, send},
    overlap::root_lock,
    *,
};
use std::{
    io::{Read, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    thread,
};

const OTHER: &str = "0.2.0-beta.1";
const UNREGISTER: u8 = 6;
const SIBLING: &str = "fedcba9876543210";

/// The tag of a request. It must speak this daemon's version: a real one
/// drops any other.
fn asked(stream: &mut UnixStream) -> Option<u8> {
    let mut len = [0; 4];
    stream.read_exact(&mut len).ok()?;
    let mut body = vec![0; u32::from_be_bytes(len) as usize];
    stream.read_exact(&mut body).unwrap();
    let text = std::str::from_utf8(&body[1..]).unwrap();
    text.starts_with(&format!(r#"[1,"{OTHER}","#))
        .then_some(body[0])
}

/// Serves this root and a sibling until `command` ends, and gives the tags it
/// answered. An unregister lets go of this root only.
fn beside(r: &Repo, phase: &str, command: &mut Command) -> (Output, Duration, Vec<u8>) {
    let ((out, took), tags) = meanwhile(r, 'a', phase, || {
        let began = Instant::now();
        (command.output().unwrap(), began.elapsed())
    });
    (out, took, tags)
}

/// The same for the daemon `letter`, until `act` ends.
fn meanwhile<T>(r: &Repo, letter: char, phase: &str, act: impl FnOnce() -> T) -> (T, Vec<u8>) {
    r.run(&["stop", "--until-start"], 0);
    fs::remove_file(r.mark()).unwrap();
    let mut owner = Owner::bound(r, letter);
    let id = r.layout().unwrap().clone_id().to_owned();
    let over = AtomicBool::new(false);
    let mut lock = Some(root_lock(r));
    thread::scope(|scope| {
        let (over, owner) = (&over, &mut owner);
        let serves = scope.spawn(move || {
            let mut tags = vec![];
            while !over.load(Relaxed) {
                let Ok((mut stream, _)) = owner.listener.as_ref().unwrap().accept() else {
                    thread::sleep(Duration::from_millis(1));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                let token = &owner.token;
                send(
                    &mut stream,
                    &format!(r#"[1,"{OTHER}","{id}","{token}","{phase}"]"#),
                );
                let Some(tag) = asked(&mut stream) else {
                    continue;
                };
                tags.push(tag);
                if tag == UNREGISTER {
                    lock = None;
                }
                let row = |id: &str, letter: &str| {
                    let registration = letter.repeat(32);
                    format!(
                        r#"{{"worktree":"{id}","phase":"active","registration":"{registration}","hostPids":[]}}"#
                    )
                };
                let mut rows = vec![row(SIBLING, "2")];
                if lock.is_some() {
                    rows.push(row(&r.id, "1"));
                }
                let (pid, rows) = (std::process::id(), rows.join(","));
                let data = match tag {
                    STATS => format!(r#"{{"server":"{token}","pid":{pid},"roots":[{rows}]}}"#),
                    _ => "{}".into(),
                };
                send(&mut stream, &format!(r#"[1,"{token}",true,{data}]"#));
            }
            owner.leaves();
            tags
        });
        let done = act();
        over.store(true, Relaxed);
        (done, serves.join().unwrap())
    })
}

fn sentence() -> String {
    format!(
        "the daemon of this clone is Squeal {OTHER}, not {}: run `squeal stop` in each worktree of the clone and end the sessions that use {OTHER}, then `squeal start`",
        env!("SQUEAL_VERSION")
    )
}

#[test]
fn a_stop_ends_only_its_own_worktree() {
    let r = Repo::new();
    let (out, took, tags) = beside(&r, "ready", r.cli().arg("stop"));
    assert_eq!(out.status.code(), Some(0), "{took:?} {out:?}");
    assert!(took < Duration::from_secs(5), "{took:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    let head = format!("Squeal daemon stopped for {};", r.root.display());
    assert!(text.starts_with(&head), "{text}");
    let acts = tags.into_iter().filter(|&tag| tag != STATS);
    assert_eq!(acts.collect::<Vec<_>>(), [UNREGISTER]);
}

#[test]
fn a_start_names_it_at_once_and_leaves_it_alone() {
    let r = Repo::new();
    let (out, took, tags) = beside(&r, "ready", r.cli().arg("start"));
    assert_eq!(out.status.code(), Some(1), "{took:?} {out:?}");
    assert!(took < Duration::from_secs(5), "{took:?}");
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        format!(
            "squeal: no daemon could be reached or started for {}: {}\n",
            r.root.display(),
            sentence()
        )
    );
    assert!(tags.iter().all(|&tag| tag == STATS), "{tags:?}");
}

#[test]
fn a_start_waits_for_one_that_is_leaving() {
    let r = Repo::new();
    r.run(&["stop", "--until-start"], 0);
    let mut owner = Owner::bound(&r, 'a');
    let id = r.layout().unwrap().clone_id().to_owned();
    let mut start = r.cli().arg("start").stdout(Stdio::piped()).spawn().unwrap();
    // Two looks, so that the start has met it and looks again.
    for _ in 0..2 {
        let (mut stream, token) = (owner.next(), &owner.token);
        send(
            &mut stream,
            &format!(r#"[1,"{OTHER}","{id}","{token}","stopping"]"#),
        );
    }
    owner.leaves();
    assert!(start.wait().unwrap().success());
}

/// A hook of `event`, before it runs.
fn hook_of(r: &Repo, event: &str, name: &str) -> Command {
    let input = squeal_json::to_string(&squeal_json::object! {
        "hook_event_name" => event, "source" => "startup", "session_id" => "s",
        "tool_calls" => squeal_json::array![], "cwd" => r.root.to_str().unwrap()
    });
    let path = r.temp.path().join("input");
    fs::write(&path, input).unwrap();
    let mut hook = r.cli();
    hook.args(["hook", "claude-code", name])
        .stdin(fs::File::open(path).unwrap());
    hook
}

/// What a hook of `event` prints.
fn hook(r: &Repo, event: &str, name: &str) -> String {
    let (out, took, _) = beside(r, "ready", &mut hook_of(r, event, name));
    assert!(out.status.success(), "{out:?}");
    assert!(took < Duration::from_secs(2), "{took:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn a_session_start_or_the_first_tool_call_says_it() {
    let out = squeal_json::parse(&hook(&Repo::new(), "SessionStart", "session-start")).unwrap();
    assert_eq!(
        out["hookSpecificOutput"]["additionalContext"].as_str(),
        Some(&*format!("SQUEAL · not running: {}", sentence()))
    );
    let repo = Repo::new();
    let tool = || hook(&repo, "PostToolBatch", "post-tool-batch");
    assert!(tool().contains(&sentence()));
    assert_eq!(tool(), "");
}

/// 032-1441: a start that cannot print its line gives its mark back late. The
/// line about a newer daemon, printed since, stays said.
#[test]
fn an_unheard_line_takes_back_only_its_own_mark() {
    let r = Repo::new();
    let tool = |letter| {
        let mut hook = hook_of(&r, "PostToolBatch", "post-tool-batch");
        let (out, _) = meanwhile(&r, letter, "ready", || hook.output().unwrap());
        String::from_utf8(out.stdout).unwrap()
    };
    let marked = || {
        let layout = r.layout().unwrap();
        let folder = fs::read_dir(layout.socket().unwrap().parent().unwrap()).unwrap();
        let mut files = folder.map(|entry| entry.unwrap().path());
        let mark = files.find(|path| path.extension().is_some_and(|x| x == "other"));
        mark.and_then(|path| fs::read(path).ok())
    };
    // Full, so that the start stands at its output with the mark of `a`.
    let (reader, mut writer) = UnixStream::pair().unwrap();
    writer.set_nonblocking(true).unwrap();
    while writer.write(&[b' '; 4096]).is_ok() {}
    writer.set_nonblocking(false).unwrap();
    let mut start = hook_of(&r, "SessionStart", "session-start");
    start.stdout(OwnedFd::from(writer));
    let (mut held, _) = meanwhile(&r, 'a', "ready", || {
        let held = start.spawn().unwrap();
        let by = Instant::now() + Duration::from_secs(5);
        while marked() != Some(vec![0xaa; 16]) {
            assert!(Instant::now() < by, "no mark of the start");
            thread::sleep(Duration::from_millis(1));
        }
        held
    });
    drop(start);
    assert!(tool('b').contains(&sentence()));
    assert!(
        held.try_wait().unwrap().is_none(),
        "the start stands no more"
    );
    drop(reader);
    held.wait().unwrap();
    assert_eq!([tool('b'), tool('b')], [""; 2]);
    // With nothing newer, one that could not print it leaves it to the next.
    let mut unheard = hook_of(&r, "PostToolBatch", "post-tool-batch");
    unheard.stdout(fs::File::open("/dev/null").unwrap());
    meanwhile(&r, 'c', "ready", || unheard.status().unwrap());
    assert!(tool('c').contains(&sentence()));
    assert_eq!(tool('c'), "");
}

/// Its own version is the only thing it is asked in, and only to end it.
#[test]
fn nothing_but_a_stop_speaks_to_it() {
    let r = Repo::new();
    r.run(&["stop", "--until-start"], 0);
    let layout = r.layout().unwrap();
    let owner = socket::Pong {
        version: OTHER.into(),
        clone_id: layout.clone_id().into(),
        incarnation: "a".repeat(32),
        lifecycle: socket::Lifecycle::Ready,
    };
    let ask = |request| {
        let end = Instant::now() + Duration::from_secs(1);
        socket::call(&layout, &owner, &request, end)
            .unwrap_err()
            .kind()
    };
    // Refused here. The other gets as far as the missing socket.
    assert_eq!(ask(Request::Abandon), std::io::ErrorKind::InvalidInput);
    assert_eq!(ask(Request::Stats), std::io::ErrorKind::NotFound);
}
