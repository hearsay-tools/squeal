use squeal_hooks::{Hook, Reply};
use squeal_json::{Value, array, object};

const G: &str = "g0123456789abcdef0123456789abcdef";
const R: &str = "r0123456789abcdef0123456789abcdef";

#[test]
fn handed_is_one_pi_generation_equal_to_the_pin() {
    let prepare = |h: &str, pin: Value, event, extra: Vec<Value>| {
        let mut a = vec![
            "prepare".into(),
            pin,
            1.into(),
            Value::Null,
            "cmd".into(),
            Value::Null,
            event,
        ];
        a.extend(extra);
        array![1, h, "s", "main", Value::Array(a)]
    };
    for event in [
        array!["start", "reload"],
        array!["run"],
        array!["boundary", true, false],
    ] {
        let v = prepare("pi", G.into(), event, vec![G.into()]);
        assert_eq!(Hook::decode(&v).unwrap().encode().unwrap(), v);
    }
    for (host, pin, extra) in [
        ("opencode", G.into(), vec![G.into()]),
        ("claude-code", G.into(), vec![G.into()]),
        ("pi", Value::Null, vec![G.into()]),
        ("pi", G.into(), vec![Value::Null]),
        ("pi", G.into(), vec![R.into()]),
        ("pi", G.into(), vec![format!("g{}", "1".repeat(32)).into()]),
        ("pi", G.into(), vec![G.into(), G.into()]),
    ] {
        assert!(Hook::decode(&prepare(host, pin, array!["wait", 1000], extra)).is_err());
    }
}

#[test]
fn pi_registration_evidence_never_comes_from_the_report_or_message() {
    let text = array!["text", "header and news"];
    let run = array!["run", "primer", "header and news"];
    for answer in [&text, &run] {
        for evidence in ["included", "cleared"] {
            let v = object! {"hook"=>array![1,"answer",G,R,answer.clone(),evidence]};
            assert_eq!(Reply::decode(&v).unwrap().encode().unwrap(), v);
        }
    }
    for bad in [
        array![1, "answer", G, R, text.clone(), "other"],
        array![1, "answer", G, R, text.clone(), Value::Null],
        array![1, "answer", G, R, text.clone(), "included", true],
        array![
            1,
            "answer",
            Value::Null,
            Value::Null,
            text.clone(),
            "cleared"
        ],
        array![1, "answer", G, Value::Null, text, "included"],
        array![1, "answer", G, R, array!["text", Value::Null], "included"],
        array![
            1,
            "answer",
            G,
            R,
            array!["run", "primer", Value::Null],
            "included"
        ],
        array![1, "answer", G, R, array!["pong"], "cleared"],
        array![1, "pending", G, 1, "cleared"],
    ] {
        assert!(Reply::decode(&object! {"hook"=>bad}).is_err());
    }
}

#[test]
fn renewal_requires_two_distinct_pins_receipt_and_header_carrier() {
    const NEXT: &str = "g1123456789abcdef0123456789abcdef";
    let text = array!["text", "header"];
    for answer in [
        text.clone(),
        array!["run", "primer", "header"],
        array!["delta", "header", 42.5, Value::Null],
    ] {
        let v = object! {"hook"=>array![1,"renewed",G,NEXT,R,answer]};
        assert_eq!(Reply::decode(&v).unwrap().encode().unwrap(), v);
    }
    for bad in [
        array![1, "renewed", G, G, R, text.clone()],
        array![1, "renewed", Value::Null, NEXT, R, text.clone()],
        array![1, "renewed", G, R, R, text.clone()],
        array![1, "renewed", G, NEXT, Value::Null, text.clone()],
        array![1, "renewed", G, NEXT, text.clone()],
        array![1, "renewed", G, NEXT, R, text, "included"],
        array![1, "renewed", G, NEXT, R, array!["text", ""]],
        array![
            1,
            "renewed",
            G,
            NEXT,
            R,
            array!["run", "primer", Value::Null]
        ],
        array![1, "renewed", G, NEXT, R, array!["delta", "", 5]],
        array![1, "renewed", G, NEXT, R, array!["report", "header"]],
    ] {
        assert!(Reply::decode(&object! {"hook"=>bad}).is_err());
    }
}
