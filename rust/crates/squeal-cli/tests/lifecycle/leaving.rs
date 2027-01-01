//! 032-542: `start` while the old owner leaves. A stand-in owner holds the
//! clone's lifetime lock and leaves at one exact step of the start.
use super::*;
use std::{
    io::{self, Read, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    thread,
};

pub(super) const REGISTER: u8 = 1;
pub(super) const STATS: u8 = 7;

pub(super) struct Owner {
    layout: Scratch,
    pub(super) listener: Option<UnixListener>,
    lock: Option<fs::File>,
    pub(super) token: String,
}

impl Owner {
    pub(super) fn new(r: &Repo) -> Self {
        r.run(&["stop", "--until-start"], 0);
        Self::bound(r, 'a')
    }

    /// Every id it hands out repeats `letter`.
    pub(super) fn bound(r: &Repo, letter: char) -> Self {
        let layout = r.layout().unwrap();
        let lock = fs::File::open(layout.lifetime_lock().unwrap()).unwrap();
        lock.try_lock().unwrap();
        let path = layout.socket().unwrap();
        let listener = UnixListener::bind(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        listener.set_nonblocking(true).unwrap();
        Self {
            layout,
            listener: Some(listener),
            lock: Some(lock),
            token: letter.to_string().repeat(32),
        }
    }

    pub(super) fn next(&self) -> UnixStream {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            if let Ok((stream, _)) = self.listener.as_ref().unwrap().accept() {
                stream.set_nonblocking(false).unwrap();
                return stream;
            }
            assert!(Instant::now() < end, "the start asked no more");
            thread::sleep(Duration::from_millis(1));
        }
    }

    pub(super) fn greet(&self, stream: &mut UnixStream, phase: &str) {
        send(stream, &self.greeting(phase));
    }
    fn greeting(&self, phase: &str) -> String {
        let version = env!("SQUEAL_VERSION");
        let (id, token) = (self.layout.clone_id(), &self.token);
        format!(r#"[1,"{version}","{id}","{token}","{phase}"]"#)
    }

    /// The start's own look, before the launcher's.
    pub(super) fn seen(&self) {
        self.greet(&mut self.next(), "ready");
    }

    /// The next request. Pings only read the greeting and hang up.
    pub(super) fn asked(&self) -> (UnixStream, u8) {
        loop {
            if let Some(asked) = self.request(self.next()) {
                return asked;
            }
        }
    }
    fn request(&self, mut stream: UnixStream) -> Option<(UnixStream, u8)> {
        self.greet(&mut stream, "ready");
        read(&mut stream).map(|tag| (stream, tag))
    }

    /// One turn of a stand-in that serves for longer than any one client waits.
    /// `reply` has the answer to a tag, if any. False: the client got none.
    pub(super) fn serve(
        &self,
        mut stream: UnixStream,
        reply: impl FnOnce(u8) -> Option<String>,
    ) -> bool {
        delivered(&mut stream, &self.greeting("ready"))
            && read(&mut stream).and_then(reply).is_some_and(|reply| {
                delivered(&mut stream, &format!(r#"[1,"{}",{reply}]"#, self.token))
            })
    }

    pub(super) fn answers(&self, tag: u8, value: &str) {
        let (mut stream, asked) = self.asked();
        assert_eq!(asked, tag);
        send(
            &mut stream,
            &format!(r#"[1,"{}",true,{value}]"#, self.token),
        );
    }

    pub(super) fn inventory(&self) -> String {
        format!(r#"{{"server":"{}","roots":[]}}"#, self.token)
    }

    /// As a real owner: the name first, then the listener, then the lock.
    pub(super) fn leaves(&mut self) {
        if self.listener.is_some() {
            fs::remove_file(self.layout.socket().unwrap()).unwrap();
        }
        self.listener = None;
        // Unlocked, not only closed: a child that another test starts at this moment holds a copy
        // of the descriptor until its exec, and the lock with it.
        if let Some(lock) = self.lock.take() {
            lock.unlock().unwrap();
        }
    }
}

/// The tag of a request. `None`: the client hung up without one.
fn read(stream: &mut UnixStream) -> Option<u8> {
    let mut len = [0; 4];
    stream.read_exact(&mut len).ok()?;
    let mut body = vec![0; u32::from_be_bytes(len) as usize];
    stream.read_exact(&mut body).unwrap();
    Some(body[0])
}

fn write(stream: &mut UnixStream, text: &str) -> io::Result<()> {
    stream.write_all(&(text.len() as u32).to_be_bytes())?;
    stream.write_all(text.as_bytes())
}

/// To a client that must still be there.
pub(super) fn send(stream: &mut UnixStream, text: &str) {
    write(stream, text).unwrap();
}

/// Whether the client was still there. Any other error is the test's fault.
/// On macOS a client that left before the first byte is not connected.
fn delivered(stream: &mut UnixStream, text: &str) -> bool {
    match write(stream, text) {
        Ok(()) => true,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::BrokenPipe
                    | io::ErrorKind::ConnectionReset
                    | io::ErrorKind::NotConnected
            ) =>
        {
            false
        }
        Err(e) => panic!("{e}"),
    }
}

/// `start` beside `owner`, which plays its part and then leaves.
pub(super) fn beside(r: &Repo, part: impl FnOnce(&mut Owner) + Send) -> Output {
    command_beside(r, &["start"], part)
}
pub(super) fn command_beside(
    r: &Repo,
    args: &[&str],
    part: impl FnOnce(&mut Owner) + Send,
) -> Output {
    let mut owner = Owner::new(r);
    // The setup stop made a store. Only an explicit start can undo
    // --until-start, so run needs an available worktree (032-1139).
    if args.first() == Some(&"run") {
        fs::remove_file(r.mark()).unwrap();
    }
    thread::scope(|scope| {
        let played = scope.spawn(move || {
            part(&mut owner);
            owner.leaves();
        });
        let out = r.cli().args(args).output().unwrap();
        // A start that gave up leaves the part unplayed. The caller tells why.
        assert!(played.join().is_ok() || !out.status.success());
        out
    })
}

#[test]
fn start_looks_again_when_the_owner_leaves_before_its_inventory() {
    type Part = fn(&mut Owner);
    let parts: [(&str, Part); 5] = [
        // The request arrives, no answer does: reset or end of file.
        ("unanswered", |o| drop(o.asked())),
        ("refused", |o| {
            let (mut stream, _) = o.asked();
            let why = socket::Refusal::Unavailable as i64;
            send(&mut stream, &format!(r#"[1,"{}",false,{why}]"#, o.token));
        }),
        ("stopping", |o| {
            o.seen();
            o.seen();
            o.greet(&mut o.next(), "stopping");
        }),
        ("replaced", |o| {
            o.seen();
            o.seen();
            o.token = "b".repeat(32);
            drop(o.asked());
        }),
        // Its name is gone before the launcher reads that it was ready.
        ("gone", |o| {
            o.seen();
            let mut last = o.next();
            fs::remove_file(o.layout.socket().unwrap()).unwrap();
            o.greet(&mut last, "ready");
            o.listener = None;
            // It still closes its store.
            thread::sleep(Duration::from_millis(300));
        }),
    ];
    let failed = parts.into_iter().filter_map(|(name, part)| {
        let r = Repo::new();
        let out = beside(&r, part);
        (!out.status.success()).then(|| (name, String::from_utf8(out.stderr).unwrap()))
    });
    assert_eq!(failed.collect::<Vec<_>>(), []);
}

/// The outcome of the lost registration is unknown, so only a new inventory
/// may follow it, never a second registration.
#[test]
fn a_registration_without_an_answer_is_followed_by_an_inventory() {
    let r = Repo::new();
    let out = beside(&r, |o| {
        o.answers(STATS, &o.inventory());
        let (stream, tag) = o.asked();
        assert_eq!(tag, REGISTER);
        drop(stream);
        assert_eq!(o.asked().1, STATS);
    });
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.starts_with("Squeal daemon spawned"), "{out:?}");
}

/// This start's registration was confirmed, so what ended it came later.
#[test]
fn a_stop_after_the_registration_wins_and_nothing_is_launched() {
    let r = Repo::new();
    let out = beside(&r, |o| {
        o.answers(STATS, &o.inventory());
        o.answers(
            REGISTER,
            &format!(r#"{{"registration":"{}"}}"#, "c".repeat(32)),
        );
        drop(o.asked());
    });
    assert_eq!(out.status.code(), Some(1));
    // It left no mark, so it can as well have crashed.
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(
        text.contains("no daemon could be reached or started"),
        "{text}"
    );
    let layout = r.layout().unwrap();
    assert!(!layout.socket().unwrap().exists());
    let lock = fs::File::open(layout.lifetime_lock().unwrap()).unwrap();
    lock.try_lock().unwrap();
}

/// The stop writes its mark only once the owner is gone.
#[test]
fn a_start_that_a_later_stop_ended_says_so() {
    let r = Repo::new();
    let mark = r.mark();
    let out = thread::scope(|scope| {
        beside(&r, |o| {
            o.answers(STATS, &o.inventory());
            o.answers(
                REGISTER,
                &format!(r#"{{"registration":"{}"}}"#, "c".repeat(32)),
            );
            drop(o.asked());
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(300));
                fs::write(&mark, r#"{"at":1}"#).unwrap();
            });
        })
    });
    assert_eq!(out.status.code(), Some(1));
    let text = String::from_utf8(out.stderr).unwrap();
    let root = r.root.display();
    assert_eq!(
        text,
        format!(
            "squeal: a later `squeal stop` ended this start of the daemon for {root}; run `squeal start` again if you want it\n"
        )
    );
    assert!(r.mark().exists());
}
