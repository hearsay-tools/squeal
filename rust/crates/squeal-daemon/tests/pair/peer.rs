//! The test executable doubles as a deliberately uncooperative dev child.
//! Its public pair token is an exact substring filter for just this test.
use super::{ENTRY, OP, Pair, TOKEN, fixture};
use rustix::process::{Pid, WaitOptions, waitpid};
use std::{
    env, fs,
    io::{self, Read, Write},
    os::{fd::AsFd, unix::net::UnixStream},
    path::Path,
    time::{Duration, Instant},
};

const REPLY: &[u8] = b"\x00\x00\x00\x01R";
const VOTE: &[u8] = b"\x00\x00\x00\x01V";

#[test]
fn private_child_abcdabcdabcdabcdabcdabcdabcdabcd() {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some(ENTRY) {
        return;
    }
    let root = Path::new(&args[1]);
    fs::write(root.join("pid"), std::process::id().to_string()).unwrap();
    #[cfg(target_os = "linux")]
    for fd in fs::read_dir("/proc/self/fd").unwrap().flatten() {
        assert_ne!(fs::read_link(fd.path()).ok(), Some(root.join("sentinel")));
    }
    let scenario = fs::read_to_string(root.join("scenario")).unwrap();
    let mut pipe = UnixStream::from(io::stdin().as_fd().try_clone_to_owned().unwrap());
    pipe.set_nonblocking(false).unwrap();
    pipe.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
    assert_eq!(env::current_dir().unwrap(), Path::new("/"));
    for key in ["PATH", "HOME", "GIT_NO_REPLACE_OBJECTS"] {
        assert!(env::var_os(key).is_none());
    }
    let mut buf = vec![0; OP.len()];
    pipe.read_exact(&mut buf).unwrap();
    assert_eq!(buf, OP);
    match scenario.as_str() {
        "missing" => return,
        "partial" => return pipe.write_all(&REPLY[..4]).unwrap(),
        "oversize" => return pipe.write_all(&[0, 32, 0, 1]).unwrap(),
        "stall" => return std::thread::sleep(Duration::from_secs(5)),
        _ => pipe.write_all(REPLY).unwrap(),
    }
    let mut vote = Vec::new();
    pipe.read_to_end(&mut vote).unwrap();
    match scenario.as_str() {
        "finish" => assert!(vote.is_empty()),
        "stall-exit" => {
            pipe.shutdown(std::net::Shutdown::Write).unwrap();
            std::thread::sleep(Duration::from_secs(5));
        }
        "extra" => pipe.write_all(REPLY).unwrap(),
        "nonzero" => std::process::exit(1),
        "lost-ack" => assert_eq!(vote, VOTE),
        "vote" => {
            assert_eq!(vote, VOTE);
            pipe.write_all(REPLY).unwrap();
        }
        _ => panic!(),
    }
}

fn exercise(name: &str, action: impl FnOnce(Pair) -> io::Result<()>) -> io::Result<()> {
    let (_tmp, root, scratch) = fixture();
    fs::write(root.join("scenario"), name).unwrap();
    // A harness descriptor with inheritance enabled must stay in the caller.
    let sentinel = fs::File::create(root.join("sentinel")).unwrap();
    rustix::io::fcntl_setfd(&sentinel, rustix::io::FdFlags::empty()).unwrap();
    let by = Instant::now() + Duration::from_millis(700);
    let result = Pair::start(&env::current_exe().unwrap(), &scratch, &root, TOKEN, OP, by)
        .and_then(|(pair, body)| {
            assert_eq!(body, b"R");
            action(pair)
        });
    assert!(Instant::now() < by + Duration::from_secs(1));
    assert!(rustix::io::fcntl_getfd(&sentinel).unwrap().is_empty());
    let pid = fs::read_to_string(root.join("pid"))
        .unwrap()
        .parse()
        .unwrap();
    let pid = Pid::from_raw(pid).unwrap();
    assert_eq!(
        waitpid(Some(pid), WaitOptions::NOHANG).unwrap_err(),
        rustix::io::Errno::CHILD
    );
    result
}

#[test]
fn same_child_reply_and_either_eof_or_one_vote() {
    exercise("finish", Pair::finish).unwrap();
    exercise("vote", |pair| {
        assert_eq!(pair.verdict(VOTE)?, b"R");
        Ok(())
    })
    .unwrap();
}

#[test]
fn failed_exchange_cannot_be_a_success_and_always_reaps() {
    for name in ["missing", "partial", "oversize", "extra", "nonzero"] {
        assert!(exercise(name, Pair::finish).is_err(), "{name}");
    }
    for name in ["stall", "stall-exit"] {
        assert_eq!(
            exercise(name, Pair::finish).unwrap_err().kind(),
            io::ErrorKind::TimedOut,
            "{name}"
        );
    }
    assert!(exercise("lost-ack", |pair| pair.verdict(VOTE).map(drop)).is_err());
    exercise("finish", |pair| {
        drop(pair);
        Ok(())
    })
    .unwrap();
}
