//! Settings that do not load stop every test, so a session hears of them once (032-908). The engine
//! ends on them soon after, and the hooks of a worktree without an engine stay silent.
use super::*;
use squeal_store::failed_runners::{FailedRunner, FailedRunners, key};

const BAD: &str = r#"{"runner":"nodeTest","jest":3}"#;
const WHY: &str = r#"squeal.config.json does not load: "runner" must be an object, got "nodeTest" (and 1 more problem)"#;

fn told(s: &Scratch, e: &WorktreeEnv, pin: &Pin, at: i64, event: Event) -> Delivery {
    let ext = live(s, e, at);
    snapshot(s, StoreKind::Main, |tx| {
        let status = ext.status(tx, pin, None)?;
        ext.delivery(
            tx,
            pin,
            &status,
            None,
            &display(),
            (event, Report::default()),
        )
    })
    .unwrap()
}
fn lines(d: &Delivery) -> Vec<String> {
    let lines = d.changes.hold_lines.iter();
    lines.map(|l| l.to_string_lossy().into_owned()).collect()
}
fn put_settings(e: &WorktreeEnv, text: &str) {
    fs::write(e.root().join("squeal.config.json"), text).unwrap();
}

#[test]
fn a_live_engine_tells_settings_that_stop_loading_once_and_so_their_repair() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let pin = startup(&s, &w, &e);
    assert!(lines(&told(&s, &e, &pin, 3, Event::Tool)).is_empty());

    put_settings(&e, BAD);
    let on_hold = format!(
        "SQUEAL · validation on hold at revision 0: {WHY}. Edits are recorded and not run until it loads; `sq setup --check` names each problem."
    );
    for event in [Event::Stop, Event::Tool] {
        let d = told(&s, &e, &pin, 4, event);
        assert!(d.speaks);
        assert_eq!(lines(&d), std::slice::from_ref(&on_hold));
    }
    let d = told(&s, &e, &pin, 4, Event::Tool);
    assert!(write(&w, move |tx| apply(tx, &d.held)));
    for event in [Event::Tool, Event::Prompt, Event::Stop] {
        assert!(!told(&s, &e, &pin, 5, event).speaks);
    }

    // Another reason is news, and not the end of the first.
    put_settings(&e, "[]");
    let d = told(&s, &e, &pin, 6, Event::Tool);
    let [line] = &lines(&d)[..] else {
        panic!("{:?}", lines(&d))
    };
    assert!(
        line.contains("does not load: must be a JSON object"),
        "{line}"
    );
    assert!(write(&w, move |tx| apply(tx, &d.held)));

    put_settings(&e, "{}");
    let d = told(&s, &e, &pin, 7, Event::Tool);
    assert_eq!(
        lines(&d),
        ["SQUEAL · validating again at revision 0: squeal.config.json loads; 0 test files queued."]
    );
    assert!(write(&w, move |tx| apply(tx, &d.held)));
    assert!(!told(&s, &e, &pin, 8, Event::Tool).speaks);
    w.close().unwrap();
}

#[test]
fn a_start_with_settings_that_do_not_load_names_the_reason_once() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    put_settings(&e, BAD);
    let w = Writers::open(&s).unwrap();
    let ext = live(&s, &e, 2);
    let root = e.root().to_str().unwrap().to_string();
    let (pin, text) = write(&w, move |tx| {
        let id = ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
        let key = Key::new(&id, "s", "main")?;
        let (facts, seed) = ext.read(tx, &key, Harness::ClaudeCode)?;
        let origin = Origin::Start {
            source: Some("startup".into()),
        };
        let opened = open(tx, &key, &origin, &facts)?;
        seed.save(tx, &opened)?;
        let owed = owed(tx, &opened.consumer)?.unwrap();
        let text = owed.seed.render(&display(), None, None, 10_000).unwrap();
        Ok((opened.consumer, text.to_string_lossy().into_owned()))
    });
    assert_eq!(text.matches(WHY).count(), 1, "{text}");
    assert!(!text.contains("still starting"), "{text}");
    assert!(!told(&s, &e, &pin, 3, Event::Tool).speaks);
    w.close().unwrap();
}

/// An engine that ends for such settings says so in the store, where the next engine replaces it.
/// The hook of the repair comes before that, and must not tell the old reason beside "loads".
#[test]
fn the_reason_that_an_ended_engine_left_is_none_when_the_settings_load() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let pin = startup(&s, &w, &e);
    let failed = |reason: &str| {
        let row = FailedRunners {
            runners: vec![FailedRunner::every(reason.into())],
            ..FailedRunners::default()
        };
        let key = key(&pin.key().identity().worktree_id.to_string());
        let sql = "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)";
        let put = move |tx: &Transaction<'_>| tx.execute(sql, [&key, &row.encode()]).map(drop);
        write(&w, put);
        let ext = live(&s, &e, 3);
        let status = snapshot(&s, StoreKind::Main, |tx| ext.status(tx, &pin, None));
        let raw = status.unwrap().raw;
        assert_eq!(raw["fullSuite"]["atCurrentRevision"], Value::Bool(false));
        raw.get("failedRunners").is_some()
    };
    let old = r#"squeal.config.json: "runner" must be an object, got "nodeTest""#;
    put_settings(&e, BAD);
    assert!(failed(old));
    put_settings(&e, "{}");
    assert!(!failed(old));
    // What is wrong beside the settings is still told.
    assert!(failed("unavailable or duplicate project j"));
    w.close().unwrap();
}
