//! Drive the real pump with a clock controlled at the end of frame decoding.
use super::*;
use crate::{Call, MARKER};
use std::process::Stdio;
use std::sync::mpsc;

fn crossing(publish: bool, expired: bool) {
    let mut command = Command::new("/bin/sh");
    command
        .env_clear()
        .env("m", MARKER)
        .args([
            "-c",
            r#"printf '%s%s\n' "$m" '{"id":1,"r":1}' "$m" '{"id":3,"r":3}' "$m" '{"id":2,"r":2}'"#,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (_writer, reader) = UnixStream::pair().unwrap();
    reader.set_nonblocking(true).unwrap();
    let (events, _) = mpsc::sync_channel(1);
    let mut host = Host::spawn(command, reader, events).unwrap();
    let end = End::default();
    let now = Instant::now();
    let earliest = now + Duration::from_secs(10);
    let later = earliest + Duration::from_secs(10);
    let mut call = |id, deadline| {
        let (send, reply) = mpsc::channel();
        host.pending.insert(
            id,
            Pending {
                id,
                deadline,
                method: Method::Run,
                send,
                answered: Default::default(),
                mark: None,
            },
        );
        Call {
            id,
            deadline,
            reply,
            answered: Default::default(),
            end: end.clone(),
        }
    };
    let final_reply = call(1, later);
    let due = call(2, earliest);
    let other = call(3, later);
    let waiter = end.clone();
    let first = std::cell::Cell::new(true);
    host.decoded_at = Some(Box::new(move || {
        if first.take() {
            return now;
        }
        // #3 is still within its own budget when #2 expires. In the second
        // case a waiter has already published the one terminal reason.
        if publish {
            let _ = waiter.set(ClientError::Lost {
                reason: "waiter".into(),
                timed_out: true,
                stderr: String::new(),
            });
        }
        if expired { earliest } else { now }
    }));
    let (_queue, input) = mpsc::channel();
    host.run(input, end.clone()).unwrap();
    assert_eq!(final_reply.wait().unwrap(), 1);
    let loss = other.wait().unwrap_err();
    assert_eq!(due.wait().unwrap_err(), loss);
    assert_eq!(end.get(), Some(&loss));
    let ClientError::Lost {
        reason,
        timed_out: true,
        ..
    } = loss
    else {
        panic!("{loss:?}")
    };
    assert_eq!(
        reason,
        if publish {
            "waiter"
        } else {
            "run #2 timed out"
        }
    );
}

#[test]
fn earliest_deadline_crossed_in_decode_loses_both_open_calls() {
    crossing(false, true);
}

#[test]
fn waiter_loss_during_decode_wins_for_both_open_calls() {
    crossing(true, true);
}

#[test]
fn published_loss_alone_prevents_settlement() {
    // A caller outside this batch can hit its guard while the pump is busy.
    crossing(true, false);
}
