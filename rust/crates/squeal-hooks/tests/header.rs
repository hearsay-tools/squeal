use squeal_hooks::{Harness, header::*};
use squeal_json::{JsString, Value, object, parse};

fn harness(row: &Value) -> Harness {
    match row["id"].as_str().unwrap() {
        "claude" => Harness::ClaudeCode,
        "ag" => Harness::Antigravity,
        "codex" => Harness::Codex,
        "pi" => Harness::Pi,
        "oc" => Harness::OpenCode,
        _ => panic!(),
    }
}

#[test]
fn production_text_and_marks() {
    let rows = include_str!("../../../../test/contracts/hooks-header/vectors.jsonl");
    assert!(rows.lines().count() >= 30);
    for (i, line) in rows.lines().enumerate() {
        let row = parse(line).unwrap();
        let command = row["command"].as_js_str().unwrap();
        let actual = match row["kind"].as_str().unwrap() {
            "primer" => {
                object! {"text" => primer(harness(&row), command), "owed" => owes_primer(harness(&row),false,true)}
            }
            "start" => start(&row, command),
            _ => panic!("unknown case"),
        };
        assert_eq!(actual, row["expected"], "line {}", i + 1);
    }
}

fn start(row: &Value, command: &JsString) -> Value {
    let harness = harness(row);
    let choice = at_start(
        harness,
        row["source"].as_js_str(),
        !row["child"].as_bool().unwrap(),
        row["registered"].as_bool().unwrap(),
    );
    let (mark, said) = match choice {
        Start::Keep => (Value::Null, Value::Null),
        Start::Primer => (
            Value::Null,
            object! {"text"=>primer(harness,command),"owes"=>false},
        ),
        Start::Register {
            at_start,
            with_primer,
            ..
        } => {
            let mark = object! {"atStart"=>at_start,"owesText"=>object!{"primer"=>with_primer}};
            let body = with_tail(harness, command, with_primer, |_| {
                "SQUEAL · registered at revision 3\nKnown failures: 0".into()
            });
            (mark, object! {"text"=>body,"owes"=>true})
        }
    };
    object! {"swept"=>matches!(choice, Start::Register{sweep:true,..}),"mark"=>mark,"said"=>said}
}
