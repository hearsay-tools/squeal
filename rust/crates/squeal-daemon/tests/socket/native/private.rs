use super::*;
use squeal_daemon::socket::native::{decode_reply, decode_request, encode_reply, encode_request};

#[test]
fn pair_binds_outer_identity_root_expiry_and_private_only_terminal_vote() {
    let (tmp, scratch) = initialized();
    let (other, foreign) = initialized();
    let root = tmp.path().canonicalize().unwrap();
    let token = "ab".repeat(16);
    let settings = settings_for(root.to_str().unwrap());
    let req = |op, hook| Request::Native {
        settings: settings.clone(),
        op,
        hook,
    };
    let op = admit(Prior::Expected(stamp(false)));
    let request = req(op.clone(), slow());
    let end = soon();
    let frame = encode_request(&scratch, &token, &request, end).unwrap();
    assert_eq!(frame[4], 12);
    assert_eq!(
        u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize,
        frame.len() - 4
    );
    let body = &frame[4..];
    let (decoded, by) = decode_request(&scratch, &token, body).unwrap();
    assert!(by <= end + Duration::from_millis(2));
    assert!(
        matches!(&decoded,Request::Native { settings: s, op: o, hook } if *s == settings && *o == op && *hook == slow())
    );
    let another = "cd".repeat(16);
    assert!(decode_request(&scratch, &another, body).is_err());
    assert!(decode_request(&foreign, &token, body).is_err());
    assert!(decode_request(&scratch, &token, &body[..body.len() - 1]).is_err());
    let mut wrong = body.to_vec();
    wrong[0] = 11;
    assert!(decode_request(&scratch, &token, &wrong).is_err());
    let mut wrong = request;
    if let Request::Native { settings, .. } = &mut wrong {
        settings.root = other.path().canonicalize().unwrap();
    }
    let packet = encode_request(&scratch, &token, &wrong, soon()).unwrap();
    assert!(decode_request(&scratch, &token, &packet[4..]).is_err());
    let reqs = [
        Request::Shutdown,
        req(Op::EnginePreflight(another.clone()), prompt()),
        req(
            Op::Leave {
                engine: Some(another.clone()),
                expected: stamp(false),
            },
            child(false),
        ),
        req(
            Op::RecordWait {
                engine: Some(another.clone()),
                expected: stamp(false),
            },
            slow(),
        ),
        req(
            Op::Leave {
                engine: None,
                expected: stamp(true),
            },
            child(false),
        ),
        req(
            Op::RecordWait {
                engine: None,
                expected: stamp(true),
            },
            slow(),
        ),
        req(
            Op::Observe,
            Hook {
                action: Action::Poll(WaitId(format!("w{token}"))),
                ..slow()
            },
        ),
        req(Op::Control { epoch: history() }, vote(true)),
        req(
            Op::Admit {
                engine: Some(another.clone()),
                prior: Prior::Missing,
            },
            prompt(),
        ),
        req(Op::PrivateVerdict, prompt()),
    ];
    for bad in reqs {
        assert!(encode_request(&scratch, &token, &bad, soon()).is_err());
    }
    assert!(encode_request(&scratch, &token, &decoded, Instant::now()).is_err());
    assert!(encode_request(&scratch, &token.to_uppercase(), &decoded, soon()).is_err());
    let report = ReportId(format!("r{}", "cd".repeat(16)));
    let terminal = success(
        Route::Private,
        H::Answer {
            generation: Some(generation()),
            report: Some(report.clone()),
            answer: Answer::Block("hold".into()),
        },
    );
    let response = encode_reply(&token, &decoded, Ok(terminal.clone())).unwrap();
    assert!(decode_reply(&token, &decoded, &response[4..]).unwrap() == Ok(terminal));
    assert!(decode_reply(&another, &decoded, &response[4..]).is_err());
    assert!(decode_reply(&token, &decoded, &response[4..response.len() - 1]).is_err());
    for reply in [
        success(Route::Unbound, pending("12")),
        success(Route::Private, pending("12")),
        success(Route::History(history()), H::Miss),
    ] {
        assert!(encode_reply(&token, &decoded, Ok(reply)).is_err());
    }
    let verdict = req(Op::PrivateVerdict, vote(false));
    let packet = encode_request(&scratch, &token, &verdict, soon()).unwrap();
    let (received, _) = decode_request(&scratch, &token, &packet[4..]).unwrap();
    let ack = success(
        Route::Private,
        H::Verdict {
            report,
            accepted: false,
        },
    );
    let data = encode_reply(&token, &received, Ok(ack.clone())).unwrap();
    assert!(decode_reply(&token, &verdict, &data[4..]).unwrap() == Ok(ack));
    assert!(decode_reply(&token, &req(Op::PrivateVerdict, vote(true)), &data[4..]).is_err());
    let refusal = encode_reply(&token, &received, Err(Refusal::Busy)).unwrap();
    assert!(decode_reply(&token, &verdict, &refusal[4..]).unwrap() == Err(Refusal::Busy));
}
