//! Pi callbacks across the real clone socket. No client, transport or writer doubles.
//! TS pi/host.ts votes on worker receipt. Here (032-97), sendMessage can
//! still throw: a refusal must leave both a header and a wake payable.
use super::{Live, Pair, Pin, Slot, StoreKind, debt, empty_start, fixture, remaining, writer};
use squeal_hooks::Harness::Pi;
use squeal_json::{Value, array, object};

// 105's registration is historical even after the verified baseline in empty_start.
const HEADER: &str = "SQUEAL · registered at revision 0\nKnown failures: 0; 0 of 1 test file is current (run on the files as they are now), and `squeal status` counts the rest.";
const PRIMER: &str = "Squeal runs this repository's checks in the background and tells you with your next tool call when one changes; a pass is silent. Read the squeal skill before you run or judge tests: it says what to do instead of a hand run, and with a failure you did not cause. `squeal checks` lists this repository's checks and when each runs; `squeal status` gives the current results.";
const VOID: &str = "void";

fn message(text: &str) -> Value {
    object! {"customType"=>"squeal", "content"=>text, "display"=>true}
}
fn header() -> Value {
    array![message(HEADER), object! {"deliverAs"=>"nextTurn"}]
}
fn run(output: Value) -> Value {
    array![object! {"squeal"=>PRIMER}, output]
}

fn play(pair: &Pair<'_>, d: &Live, scenario: &str, later: &[&str]) -> Value {
    let input = object! {
        "facts"=>pair.shim_facts(d,0,Pi,"pi","main"),
        "linked"=>pair.roots[1].name(), "scenario"=>scenario,
        "release"=>super::layout::home(&pair.roots[0]).join("release").to_str().unwrap()
    };
    let result = pair.js(0, include_str!("pi/host.mjs"), &input);
    let mut phases = vec!["open".to_owned(), "prepare".to_owned()];
    phases.extend(later.iter().map(|phase| format!("linked:{phase}")));
    assert_eq!(result["phases"], Value::from(phases), "{scenario}");
    result
}

fn vote(replies: &Value, at: usize, report: &Value, accepted: bool) {
    let token = report.as_str().unwrap();
    assert!(token.starts_with('r') && token.len() == 33);
    assert_eq!(replies[at], array!["verdict", token, accepted]);
}

fn opened(result: &Value, offset: usize, accepted: bool) -> &str {
    let r = &result["replies"];
    let g = r[offset][1].as_str().unwrap();
    assert_eq!(r[offset], array!["opened", g]);
    let report = &r[offset + 1][2];
    assert_eq!(
        r[offset + 1],
        array![
            "answer",
            g,
            report.clone(),
            array!["text", HEADER],
            "included"
        ]
    );
    vote(r, offset + 2, report, accepted);
    g
}

fn kept(result: &Value, g: &str) {
    let r = &result["replies"];
    assert_eq!(r[0], array!["kept", g]);
    assert_eq!(
        r[1],
        array!["answer", g, Value::Null, array!["text", Value::Null]]
    );
}

fn paid(pair: &Pair<'_>, generation: &str) -> Pin {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let pin = pair.key(0, "pi", "main").resolve(tx)?.unwrap();
        assert_eq!(pin.generation().0, generation);
        assert_eq!(pin.harness(tx)?, Pi);
        assert!(pin.read(tx, Slot::RegistrationOwed)?.stored().is_none());
        assert!(pair.key(1, "pi", "main").resolve(tx)?.is_none());
        for prefix in ["dev.hook-seed:%", "dev.lifecycle-lines:%"] {
            assert_eq!(
                tx.query_row(
                    "SELECT count(*) FROM meta WHERE key LIKE ?",
                    [prefix],
                    |r| r.get::<_, i64>(0)
                )?,
                0
            );
        }
        Ok(pin)
    })
    .unwrap()
}

fn startup(pair: &Pair<'_>, d: &Live) -> Pin {
    let a = play(pair, d, "startup", &["prepare"; 3]);
    let g = opened(&a, 0, true);
    assert_eq!(a["attempts"], array![header()]);
    assert_eq!(a["accepted"], array![array![header()]]);
    assert_eq!(
        a["calls"],
        array![VOID, run(VOID.into()), VOID, run(VOID.into()), VOID]
    );
    let r = &a["replies"];
    assert_eq!(r[3], cleared(g, array!["run", PRIMER, Value::Null]));
    quiet_tail(r, 4, g);
    paid(pair, g)
}

fn cleared(g: &str, answer: Value) -> Value {
    array!["answer", g, Value::Null, answer, "cleared"]
}

// An unavailable owner would also yield undefined callbacks. Require real answers.
fn quiet_tail(r: &Value, at: usize, g: &str) {
    assert_eq!(r.as_array().unwrap().len(), at + 2);
    assert_eq!(r[at], cleared(g, array!["text", Value::Null]));
    assert_eq!(r[at + 1], cleared(g, array!["run", PRIMER, Value::Null]));
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn rejected_start_keeps_debt_until_the_run_renews_and_pays_once() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let a = play(pair, &d, "reject", &[]);
        let old = opened(&a, 0, false);
        assert_eq!(a["replies"].as_array().unwrap().len(), 3);
        assert_eq!(a["calls"], array![VOID]);
        assert_eq!(a["attempts"], array![header()]);
        assert_eq!(a["accepted"], array![array![]]);
        let pin = debt(pair, &pair.key(0, "pi", "main"), Pi, false, true);
        assert_eq!(pin.generation().0, old);
        let b = play(pair, &d, "renew", &["prepare"; 3]);
        kept(&b, old);
        assert_eq!(b["attempts"], array![]);
        assert_eq!(
            b["calls"],
            array![
                VOID,
                run(object! {"message"=>message(HEADER)}),
                VOID,
                run(VOID.into()),
                VOID
            ]
        );
        let r = &b["replies"];
        let new = r[2][2].as_str().unwrap();
        assert_ne!(old, new);
        assert_eq!(
            r[2],
            array![
                "renewed",
                old,
                new,
                r[2][3].clone(),
                array!["run", PRIMER, HEADER]
            ]
        );
        vote(r, 3, &r[2][3], true);
        quiet_tail(r, 4, new);
        paid(pair, new);
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn stale_shutdown_cannot_end_the_replacement_from_a_linked_cwd() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let first = startup(pair, &d);
        let a = play(pair, &d, "replace", &["open", "prepare", "prepare", "end"]);
        let old = opened(&a, 0, true);
        let new = opened(&a, 3, true);
        assert_ne!(first.generation().0, old);
        assert_ne!(old, new);
        assert_eq!(
            a["calls"],
            array![VOID, VOID, array![object! {}, VOID], VOID, VOID]
        );
        assert_eq!(a["attempts"], array![header(), header()]);
        assert_eq!(a["accepted"], array![array![header()], array![header()]]);
        let r = &a["replies"];
        assert_eq!(r.as_array().unwrap().len(), 8);
        // Conflict on both stale run and shutdown, not successful silence.
        assert_eq!(r[6], array!["refused", 4]);
        assert_eq!(r[7], array!["refused", 4]);
        paid(pair, new);
        let b = play(pair, &d, "end", &["end"]);
        kept(&b, new);
        assert_eq!(b["calls"], array![VOID, VOID, VOID]);
        assert_eq!(b["attempts"], array![]);
        assert_eq!(b["replies"].as_array().unwrap().len(), 3);
        assert_eq!(b["replies"][2], array!["ended", 1]);
        remaining(pair, 0);
        pair.shutdown(d);
    });
}

#[path = "pi/news.rs"]
mod news;
