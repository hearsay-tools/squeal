#![cfg(feature = "daemon-allocator")]

#[path = "pair/peer.rs"]
mod peer;

use squeal_daemon::{
    VERSION,
    scratch::Scratch,
    socket::pair::{ENTRY, Pair},
};
use squeal_store::StoreKind;
use std::{
    fs,
    io::{Read, Write},
    os::{
        fd::OwnedFd,
        unix::{
            fs::PermissionsExt,
            net::{UnixDatagram, UnixStream},
        },
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const DEV: &str = env!("CARGO_BIN_EXE_squeal-dev");
const OP: &[u8] = b"\x00\x00\x00\x02\x0c?";
const TOKEN: &str = "abcdabcdabcdabcdabcdabcdabcdabcd";

#[test]
fn private_entry_never_prints_even_on_bad_arguments() {
    let output = Command::new(DEV).env_clear().arg(ENTRY).output().unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

fn fixture() -> (tempfile::TempDir, PathBuf, Scratch) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git init -q"])
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .current_dir(&root)
            .status()
            .unwrap()
            .success()
    );
    let scratch = Scratch::initialize(&root).unwrap();
    (tmp, root, scratch)
}

#[test]
fn malformed_request_is_not_an_operation() {
    let (_tmp, root, scratch) = fixture();
    let by = Instant::now() + Duration::from_secs(2);
    assert!(Pair::start(Path::new(DEV), &scratch, &root, TOKEN, OP, by).is_err());
    assert!(!scratch.socket().unwrap().exists());
    for kind in StoreKind::ALL {
        assert_eq!(scratch.database(kind).unwrap().metadata().unwrap().len(), 0);
    }
}

fn child(root: &Path, id: &str, peer: OwnedFd) -> Child {
    Command::new(DEV)
        .arg(ENTRY)
        .arg(root)
        .args([id, TOKEN, VERSION])
        .env_clear()
        .stdin(Stdio::from(peer))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn rejected(mut child: Child) {
    let by = Instant::now() + Duration::from_secs(5);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= by {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("private child outlived its receive budget");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty() && out.stderr.is_empty());
}

#[test]
fn invalid_lengths_partial_frame_and_caller_loss_are_not_operations() {
    let (_tmp, root, scratch) = fixture();
    for input in [&[][..], &[0, 0], &[0; 4], &[0, 4, 0, 1], &[0, 0, 0, 2, 12]] {
        let (mut client, peer) = UnixStream::pair().unwrap();
        client.write_all(input).unwrap();
        // No shutdown or final control packet, as when the caller uses _exit.
        drop(client);
        rejected(child(&root, scratch.clone_id(), peer.into()));
    }
}

#[test]
fn an_open_sender_cannot_extend_the_receive_budget() {
    let (_tmp, root, scratch) = fixture();
    let (mut client, peer) = UnixStream::pair().unwrap();
    let start = Instant::now();
    let process = child(&root, scratch.clone_id(), peer.into());
    client.write_all(&[0, 0, 0, 2, 12]).unwrap();
    rejected(process);
    assert!(start.elapsed() >= Duration::from_secs(2));
    assert_eq!(client.read(&mut [0]).unwrap(), 0);
}

#[test]
fn a_foreign_anchor_or_wrong_descriptor_cannot_reach_the_handler() {
    let (_tmp, root, scratch) = fixture();
    let (_other, foreign, _) = fixture();
    let (mut client, peer) = UnixStream::pair().unwrap();
    client.write_all(OP).unwrap();
    rejected(child(&foreign, scratch.clone_id(), peer.into()));
    let (client, peer) = UnixDatagram::pair().unwrap();
    client.send(&OP[..4]).unwrap();
    client.send(&OP[4..]).unwrap();
    rejected(child(&root, scratch.clone_id(), peer.into()));
    rejected(child(
        &root,
        scratch.clone_id(),
        fs::File::open("/dev/null").unwrap().into(),
    ));
}

#[test]
fn invalid_frame_budget_executable_or_anchor_stops_before_spawn() {
    let (_tmp, root, scratch) = fixture();
    let (_other, foreign, _) = fixture();
    let fake = std::env::current_exe().unwrap();
    let by = Instant::now() + Duration::from_secs(2);
    let mut huge = vec![0; 256 * 1024 + 5];
    huge[..4].copy_from_slice(&[0, 4, 0, 1]);
    for packet in [&[][..], &[0; 4], &OP[..5], &huge, &[OP, OP].concat()] {
        assert!(Pair::start(&fake, &scratch, &root, TOKEN, packet, by).is_err());
    }
    assert!(Pair::start(&fake, &scratch, &root, TOKEN, OP, Instant::now()).is_err());
    assert!(Pair::start(&fake, &scratch, &foreign, TOKEN, OP, by).is_err());
    assert!(Pair::start(&fake, &scratch, &root, "bad", OP, by).is_err());
    assert!(Pair::start(Path::new("squeal-dev"), &scratch, &root, TOKEN, OP, by).is_err());
    assert!(!root.join("pid").exists());
    assert!(!foreign.join("pid").exists());
}

#[test]
fn valid_private_preflight_is_unavailable_without_a_driver() {
    use squeal_daemon::socket::{Refusal, Request, Settings, native};
    use squeal_hooks::{Action, Event, Harness, Hook, Prepare};
    let (_tmp, root, scratch) = fixture();
    let by = Instant::now() + Duration::from_secs(2);
    let request = Request::Native {
        settings: Settings {
            root: root.clone(),
            home: "/tmp".into(),
            git: "/usr/bin/git".into(),
            node: "/usr/bin/true".into(),
            bundle: "/usr/bin/true".into(),
            env: [("PATH".into(), "/usr/bin:/bin".into())].into(),
        },
        op: native::Operation::Preflight,
        hook: Hook {
            harness: Harness::ClaudeCode,
            session: "s".into(),
            agent: "main".into(),
            action: Action::Prepare(Box::new(Prepare {
                generation: None,
                started_ms: 1,
                process: None,
                command: "squeal".into(),
                skill: None,
                event: Event::Start { source: None },
            })),
        },
    };
    let packet = native::encode_request(&scratch, TOKEN, &request, by).unwrap();
    let (pair, body) = Pair::start(Path::new(DEV), &scratch, &root, TOKEN, &packet, by).unwrap();
    assert!(matches!(
        native::decode_reply(TOKEN, &request, &body),
        Ok(Err(Refusal::Unavailable))
    ));
    pair.finish().unwrap();
    assert!(!scratch.socket().unwrap().exists());
    for kind in StoreKind::ALL {
        assert_eq!(scratch.database(kind).unwrap().metadata().unwrap().len(), 0);
    }
}
