use super::*;
use squeal_daemon::launch::ServerGuard;
use std::{
    io::{Seek, SeekFrom},
    process::Stdio,
    sync::mpsc,
    thread,
};

#[test]
fn pre_tool_refuses_a_pending_reply_without_polling() {
    let mut f = Fixture::new();
    f.name = "pre-tool-use";
    let peer = Arc::new(Peer(Mutex::default(), |_| pending(1)));
    assert_eq!(f.quiet(peer.clone()).decision, Decision::Miss);
    assert_eq!(peer.0.lock().unwrap().len(), 1);
}

#[test]
fn waiter_drops_a_stalled_poll_reply_past_the_original_budget() {
    let mut f = Fixture::new();
    f.budget = Duration::from_millis(350);
    let (release, rx) = mpsc::channel();
    let rx = Mutex::new(rx);
    let peer = Arc::new(Peer(Mutex::default(), move |step| match step {
        0 => Reply::Pending {
            wait: wait(1),
            retry_ms: 100,
        },
        1 => {
            // Return the wake only after the client has returned on its own.
            let _ = rx.lock().unwrap().recv_timeout(Duration::from_secs(2));
            held(Answer::Wake("too late".into()))
        }
        _ => verdict(true),
    }));
    let guard = ServerGuard::acquire(&f.scratch).unwrap();
    struct Deadlines<H>(Arc<H>, Mutex<Vec<Instant>>);
    impl<H: Handler> Handler for Deadlines<H> {
        fn handle(&self, req: Request, by: Instant) -> socket::Reply {
            self.1.lock().unwrap().push(by);
            self.0.handle(req, by)
        }
    }
    let deadlines = Arc::new(Deadlines(peer.clone(), Mutex::default()));
    let (server, mut provider) = serve(&f, &guard, deadlines.clone());
    let (mut reader, writer) = pipe().unwrap();
    let result = f.invoke(&mut provider, &writer, &writer);
    release.send(()).unwrap();
    server.close().unwrap();
    drop(writer);
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).unwrap();
    assert!(bytes.is_empty());
    assert_eq!(result.exit, 0);
    assert_eq!(result.decision, Decision::Miss);
    assert_eq!(result.verdict, None);
    assert!(peer.0.lock().unwrap()[1..] == [Action::Poll(wait(1))]);
    // Compare the wire deadlines, not how long CI took. A fresh budget on
    // poll would have added at least the 100 ms retry to the first deadline.
    let ends = deadlines.1.lock().unwrap();
    assert!(ends[1] <= ends[0] + Duration::from_millis(25));
}

#[test]
fn lost_vote_reply_after_output_is_ambiguous_never_replayed() {
    let mut f = Fixture::new();
    f.budget = Duration::from_millis(350);
    let (release, rx) = mpsc::channel();
    let rx = Mutex::new(rx);
    let peer = Arc::new(Peer(Mutex::default(), move |step| match step {
        0 => held(Answer::Wake("seen".into())),
        _ => {
            let _ = rx.lock().unwrap().recv_timeout(Duration::from_secs(2));
            verdict(true)
        }
    }));
    let guard = ServerGuard::acquire(&f.scratch).unwrap();
    let (server, mut provider) = serve(&f, &guard, peer.clone());
    let (mut reader, writer) = pipe().unwrap();
    let result = f.invoke(&mut provider, &writer, &writer);
    release.send(()).unwrap();
    server.close().unwrap();
    drop(writer);
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"seen");
    assert_eq!(result.exit, 2);
    assert_eq!(result.verdict, None);
    assert!(
        peer.0.lock().unwrap()[1..]
            == [Action::Verdict {
                report: report(),
                accepted: true
            }]
    );
}

#[test]
fn replacement_during_stream_drain_never_receives_the_old_vote() {
    let f = Fixture::new();
    let guard = ServerGuard::acquire(&f.scratch).unwrap();
    let first = Arc::new(Peer(Mutex::default(), |_| {
        held(Answer::Wake("!".repeat(256 * 1024).into()))
    }));
    let second = Arc::new(Peer(Mutex::default(), |_| verdict(true)));
    let (server, mut provider) = serve(&f, &guard, first.clone());
    let (mut reader, writer) = pipe().unwrap();
    thread::scope(|scope| {
        let worker = scope.spawn(|| {
            let w = writer;
            f.invoke(&mut provider, &w, &w)
        });
        reader.read_exact(&mut [0]).unwrap();
        server.close().unwrap();
        let (replacement, _) = serve(&f, &guard, second.clone());
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).unwrap();
        let result = worker.join().unwrap();
        replacement.close().unwrap();
        assert_eq!(bytes.len(), 256 * 1024 - 1);
        assert_eq!(result.exit, 2);
        assert_eq!(result.verdict, None);
    });
    assert_eq!(first.0.lock().unwrap().len(), 1);
    assert!(second.0.lock().unwrap().is_empty());
}

#[test]
fn byte_gate_sees_only_complete_bounded_input() {
    let mut f = Fixture::new();
    let mut input = tempfile::tempfile().unwrap();
    let (_reader, out) = pipe().unwrap();
    for len in [MAX_STDIN_BYTES, MAX_STDIN_BYTES + 1] {
        input.set_len(len as u64).unwrap();
        input.seek(SeekFrom::Start(0)).unwrap();
        let mut seen = false;
        let result = run(
            &f.entry(),
            Streams::new(&input, &out, &out),
            &mut Route(f.at.clone()),
            &mut Stall,
            |bytes| {
                seen = true;
                assert_eq!(bytes.len(), len);
                false
            },
        );
        assert_eq!(result.decision, Decision::Skipped);
        assert_eq!(seen, len == MAX_STDIN_BYTES);
    }
    let (stdin, mut open) = pipe().unwrap();
    open.write_all(INPUT.as_bytes()).unwrap();
    f.budget = Duration::from_millis(50);
    let result = run(
        &f.entry(),
        Streams::new(&stdin, &out, &out),
        &mut Route(f.at.clone()),
        &mut Stall,
        |_| panic!("no EOF"),
    );
    assert_eq!(result.decision, Decision::Skipped);
}

struct Stall;
impl Provider for Stall {
    fn prepare(&mut self, _: Admission<'_>) -> Result<Option<Prepared>, Fault> {
        let marker = std::env::var_os("INVOCATION_CHILD").expect("only a disposable child");
        fs::write(marker, b"1").unwrap();
        thread::sleep(Duration::from_secs(3));
        panic!("a slow provider must not survive the pre-tool deadline")
    }
    fn end_session(&mut self, _: &Input, _: &[Location], _: &Entry) -> Result<(), Fault> {
        panic!()
    }
}

#[test]
fn dedicated_process_interrupts_a_stalled_pre_tool_provider() {
    if std::env::var_os("INVOCATION_CHILD").is_some() {
        let (harness, budget) = if std::env::var_os("SHORT_BUDGET").is_some() {
            (Harness::ClaudeCode, Duration::from_millis(350))
        } else {
            (Harness::Antigravity, Duration::from_secs(5))
        };
        let options = Options::new(harness, "squeal".into(), |_| None);
        let entry = Entry {
            name: "pre-tool-use",
            options: &options,
            process: None,
            started_ms: 123,
            deadline: Instant::now() + budget,
            cancelled: &AtomicBool::new(false),
        };
        let mut roots = Route(Location {
            root: "/fixture".into(),
            common_dir: "/fixture/.git".into(),
        });
        stdio(&entry, &mut roots, &mut Stall, |_| true);
        panic!("watchdog failed to exit");
    }
    for short in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", thread::current().name().unwrap(), "--quiet"])
            .env_clear()
            .env("INVOCATION_CHILD", dir.path().join("entered"))
            .current_dir(dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if short {
            command.env("SHORT_BUDGET", "1");
        }
        let mut child = command.spawn().unwrap();
        let input = concat!(
            r#"{"conversationId":"s","#,
            r#""session_id":"s","#,
            r#""cwd":"/fixture","#,
            r#""hookEventName":"PreToolUse","#,
            r#""hook_event_name":"PreToolUse"}"#,
        );
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(fs::read(dir.path().join("entered")).unwrap(), b"1");
        assert!(output.stderr.is_empty());
        // The test runner writes a banner before entering the test.
        assert!(!output.stdout.contains(&b'{'));
    }
}
