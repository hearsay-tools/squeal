//! Script only the peer, using the real inherited pair, framing and shell streams.
use super::*;
use socket::native::{decode_request, encode_reply};
use std::{
    env, io,
    os::{
        fd::AsFd,
        unix::{fs::symlink, net::UnixStream},
    },
};

#[path = "slow.rs"]
mod slow;

fn read(stream: &mut UnixStream, scratch: &Scratch, nonce: &str) -> Request {
    let mut header = [0; 4];
    stream.read_exact(&mut header).unwrap();
    let len = u32::from_be_bytes(header) as usize;
    assert!(len <= 256 * 1024);
    let mut body = vec![0; len];
    stream.read_exact(&mut body).unwrap();
    decode_request(scratch, nonce, &body).unwrap().0
}

#[test]
fn peer() {
    let args: Vec<_> = env::args()
        .skip_while(|a| a != socket::pair::ENTRY)
        .collect();
    if args.is_empty() {
        return;
    }
    let [_, anchor, _, nonce, _] = &args[..] else {
        panic!()
    };
    let root = Path::new(anchor);
    let scratch = Scratch::open(root).unwrap();
    let mut stream = UnixStream::from(io::stdin().as_fd().try_clone_to_owned().unwrap());
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let first = read(&mut stream, &scratch, nonce);
    let Request::Native {
        settings,
        op: Operation::Admit { engine: None, .. },
        hook,
    } = &first
    else {
        panic!()
    };
    let case = fs::read_to_string(root.join("case")).unwrap();
    let immediate = case.starts_with("immediate");
    let send = |req: &Request, reply| {
        encode_reply(
            nonce,
            req,
            Ok(Envelope::Hook {
                route: Target::Private,
                reply,
            }),
        )
        .unwrap()
    };
    let offer = Reply::Answer {
        generation: Some(generation()),
        report: (!immediate).then(report),
        answer: Answer::Wake("private".into()),
    };
    stream.write_all(&send(&first, offer)).unwrap();
    let mut trace = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(root.join("trace"))
        .unwrap();
    if immediate {
        assert_eq!(stream.read(&mut [0]).unwrap(), 0);
        trace.write_all(b"finished").unwrap();
        if case == "immediate-failed" {
            std::process::exit(7);
        }
        return;
    }
    let second = read(&mut stream, &scratch, nonce);
    let Request::Native {
        settings: s,
        op: Operation::PrivateVerdict,
        hook: h,
    } = &second
    else {
        panic!()
    };
    let positive = case != "broken";
    assert!(
        s == settings
            && *h
                == squeal_hooks::Hook {
                    action: voted(positive),
                    ..hook.clone()
                }
    );
    assert_eq!(stream.read(&mut [0]).unwrap(), 0);
    write!(trace, "vote:{positive}").unwrap();
    if case != "lost" {
        stream.write_all(&send(&second, verdict(positive))).unwrap();
    }
}

#[test]
fn exact_private_vote_or_confirmed_finish_without_reopening() {
    for (case, expected, vote, trace) in [
        ("immediate", "private", None, "finished"),
        ("immediate-failed", "", None, "finished"),
        ("held", "private", Some(true), "vote:true"),
        ("broken", "", Some(false), "vote:false"),
        ("lost", "private", None, "vote:true"),
    ] {
        let f = Fixture::new();
        let root = Path::new(&f.at.root);
        symlink(env::current_exe().unwrap(), root.join("suite")).unwrap();
        fs::write(root.join("case"), case).unwrap();
        let dev = root.join("dev");
        fs::write(
            &dev,
            "#!/bin/sh\nexec \"$2/suite\" --exact invocation::join::private::peer -- \"$@\"\n",
        )
        .unwrap();
        fs::set_permissions(dev, fs::Permissions::from_mode(0o700)).unwrap();
        let mut provider = native_provider(&f, native::Target::Absent);
        let (reader, writer) = pipe().unwrap();
        let mut reader = (case != "broken").then_some(reader);
        let result = f.invoke(&mut provider, &writer, &writer);
        drop(writer);
        let mut text = String::new();
        if let Some(reader) = &mut reader {
            reader.read_to_string(&mut text).unwrap();
        }
        assert_eq!(text, expected, "{case}");
        assert_eq!(result.verdict, vote, "{case}");
        assert_eq!(result.exit, if case == "immediate-failed" { 0 } else { 2 });
        assert_eq!(fs::read_to_string(root.join("trace")).unwrap(), trace);
    }
}
