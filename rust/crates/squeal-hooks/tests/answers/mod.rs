use squeal_hooks::*;
use squeal_json::{Value, array, object, parse, to_string};

const G: &str = "g0123456789abcdef0123456789abcdef";
const W: &str = "w0123456789abcdef0123456789abcdef";
const R: &str = "r0123456789abcdef0123456789abcdef";

#[test]
fn no_answer_is_not_a_silent_settle_or_silent_shell() {
    for (raw, kind) in [
        (r#"[1,"miss"]"#, 0),
        (r#"[1,"answer",null,null,["silent"]]"#, 1),
        (r#"[1,"answer",null,null,["report",null]]"#, 2),
    ] {
        let v = object! {"hook"=>parse(raw).unwrap()};
        let reply = Reply::decode(&v).unwrap();
        assert_eq!(reply.encode().unwrap(), v);
        assert_eq!(
            match reply {
                Reply::Miss => 0,
                Reply::Answer {
                    answer: Answer::Silent,
                    ..
                } => 1,
                Reply::Answer {
                    answer: Answer::Report(None),
                    ..
                } => 2,
                _ => panic!("wrong answer family"),
            },
            kind
        );
    }
}

#[test]
fn all_host_answers_survive_d9_including_absent_and_null_primer() {
    for a in [
        r#"["context","hello"]"#,
        r#"["deny","x\ud800"]"#,
        r#"["block","hold"]"#,
        r#"["continue","news"]"#,
        r#"["wake","wake"]"#,
        r#"["text",null]"#,
        r#"["text","header"]"#,
        r#"["reason",null]"#,
        r#"["reason","denied"]"#,
        r#"["report","stop"]"#,
        r#"["run","primer",null]"#,
        r#"["run",null,"news"]"#,
        r#"["register",true,"header","primer",23.5]"#,
        r#"["register",false,null,null,null]"#,
        r#"["delta","news",null]"#,
        r#"["delta",null,0,null]"#,
        r#"["delta","news",1500,"p"]"#,
        r#"["endTurn",false]"#,
        r#"["pong"]"#,
    ] {
        let v = object! {"hook"=>array![1,"answer",G,Value::Null,parse(a).unwrap()]};
        let reply = Reply::decode(&v).unwrap();
        assert_eq!(reply.encode().unwrap(), v);
        assert_eq!(to_string(&reply.encode().unwrap()), to_string(&v));
    }
}

#[test]
fn pins_are_not_interchangeable_and_verdict_replies_echo_exact_vote() {
    for data in [
        array![1, "answer", G, R, array!["text", "hey"]],
        array![1, "pending", W, MAX_POLL_MS as i64],
        array![1, "cancelled", W],
        array![1, "verdict", R, true],
    ] {
        let v = object! {"hook"=>data};
        assert_eq!(Reply::decode(&v).unwrap().encode().unwrap(), v);
        assert!(LifecycleReply::decode(&v).is_err());
    }
    let vote = Hook::decode(&array![1, "pi", "s", "main", array!["verdict", R, true]]).unwrap();
    for (id, accepted, ok) in [
        (R, true, true),
        (R, false, false),
        ("r0123456789abcdef0123456789abcdee", true, false),
    ] {
        let reply = Reply::decode(&object! {"hook"=>array![1,"verdict",id,accepted]}).unwrap();
        assert_eq!(reply.matches_control(&vote.action), ok);
    }
    for data in [
        array![1, "opened", G],
        array![1, "ended", 1],
        array![1, "ended", 0],
    ] {
        let v = object! {"hook"=>data};
        assert_eq!(LifecycleReply::decode(&v).unwrap().encode().unwrap(), v);
        assert!(Reply::decode(&v).is_err());
    }
}

#[test]
fn reject_wrong_metadata_unknown_answers_and_unbounded_delays() {
    for data in [
        array![1, "answer", G, W, array!["text", "hey"]],
        array![1, "pending", W, 0],
        array![1, "pending", W, 1001],
        array![1, "pending", R, 1],
        array![1, "answer", G, Value::Null, array!["report"]],
        array![
            1,
            "answer",
            G,
            Value::Null,
            array!["delta", Value::Null, -1]
        ],
        array![1, "answer", G, Value::Null, array!["arbitrary"]],
        array![1, "verdict", R, Value::Null],
        array![2, "miss"],
        array![1, "miss", true],
    ] {
        assert!(Reply::decode(&object! {"hook"=>data}).is_err());
    }
    assert!(Reply::decode(&object! {"hook"=>array![1,"miss"],"other"=>true}).is_err());
    let large =
        object! {"hook"=>array![1,"answer",G,R,array!["context","x".repeat(MAX_REPLY_BYTES)]]};
    assert!(matches!(Reply::decode(&large), Err(Error::TooLarge)));
}

#[test]
fn documented_js_payloads_are_canonical_and_decodable() {
    let examples = include_str!("../../NOTES.md")
        .split_once("```jsonl\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    assert_eq!(examples.lines().count(), 14);
    for (i, line) in examples.lines().enumerate() {
        let v = parse(line).unwrap();
        let encoded = match i {
            0 | 12 => Hook::decode_lifecycle(&v).unwrap().encode(),
            1 | 13 => LifecycleReply::decode(&v).unwrap().encode(),
            i if i % 2 == 0 => Hook::decode(&v).unwrap().encode(),
            _ => Reply::decode(&v).unwrap().encode(),
        };
        assert_eq!(to_string(&encoded.unwrap()), line);
    }
}
