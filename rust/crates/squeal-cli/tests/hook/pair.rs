//! Double for the trusted private child. Use the actual pair codec, without
//! requiring a daemon allocator build or a particular installed launcher.
use super::*;
use squeal_daemon::socket::{
    Request,
    native::{self, Operation},
};
use std::{
    io::Read,
    os::{fd::AsFd, unix::net::UnixStream},
    time::Duration,
};

pub fn dev(path: &Path, launch: &str) {
    let script = r#"#!/bin/sh
if [ "$1" = private-pair ]; then
    export TEST_PAIR_ANCHOR="$2" TEST_PAIR_TOKEN="$4"
    exec "${0%/*}/pair" --exact pair::respond --ignored
fi
[ "$#" = 2 ] && [ "$1" = serve-inherited ] && [ "$2" = "${0%/*}/main" ] || exit 1
: > "${0%/*}/launched"
"#;
    fs::write(path, format!("{script}{launch}\nexit 1\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
#[ignore = "test double invoked through the fixture's dev script"]
fn respond() {
    let Ok(anchor) = std::env::var("TEST_PAIR_ANCHOR") else {
        return;
    };
    let token = std::env::var("TEST_PAIR_TOKEN").unwrap();
    let scratch = Scratch::open(Path::new(&anchor)).unwrap();
    let mut stream = UnixStream::from(std::io::stdin().as_fd().try_clone_to_owned().unwrap());
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut len = [0; 4];
    stream.read_exact(&mut len).unwrap();
    let n = u32::from_be_bytes(len) as usize;
    assert!(n <= 256 * 1024);
    let mut packet = vec![0; n];
    stream.read_exact(&mut packet).unwrap();
    let (req, _) = native::decode_request(&scratch, &token, &packet).unwrap();
    let base = Path::new(&anchor).parent().unwrap();
    let Request::Native { op, .. } = &req else {
        panic!()
    };
    let reply = match op {
        Operation::Preflight => {
            fs::write(base.join("preflight"), []).unwrap();
            native::Reply::Prelude {
                eligible: true,
                stamp: None,
            }
        }
        Operation::Admit { engine: None, .. } => {
            fs::write(base.join("admitted"), []).unwrap();
            native::Reply::Hook {
                route: native::Route::Private,
                reply: squeal_hooks::Reply::Miss,
            }
        }
        _ => panic!(),
    };
    stream
        .write_all(&native::encode_reply(&token, &req, Ok(reply)).unwrap())
        .unwrap();
}
