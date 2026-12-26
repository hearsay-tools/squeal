mod guards;
mod late;
mod told;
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
    let rows = include_str!("../../../../../test/contracts/hooks-header/vectors.jsonl");
    assert_eq!(rows.lines().count(), 128);
    for (i, line) in rows.lines().enumerate() {
        let row = parse(line).unwrap();
        let command = row["command"].as_js_str().unwrap();
        let d = Display {
            command,
            zone: &UTC,
        };
        let actual = match row["kind"].as_str().unwrap() {
            "primer" => {
                object! {"text" => primer(harness(&row), command), "owed" => owes_primer(harness(&row),false,true)}
            }
            "start" => start(&row, command),
            "header" => summary(&row, &d),
            "news" => news(&row, &d),
            "changes" => changes(&row, &d),
            "late" => late::notice(&row, &d),
            "bound" => {
                assert_eq!(
                    late::bound(&row["timing"]),
                    squeal_text::decode::number(&row["expected"], "bound").unwrap()
                );
                continue;
            }
            "fit" => Value::from(fit_uncovered(&texts(&row["paths"], "paths").unwrap())),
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
            let h = Header::decode(&object! {"revision"=>3}, false).unwrap();
            let body = with_tail(harness, command, with_primer, |max| {
                registration(&h, &[], &"w".into()).render(
                    &Display {
                        command,
                        zone: &UTC,
                    },
                    max,
                )
            })
            .unwrap();
            (mark, object! {"text"=>body,"owes"=>true})
        }
    };
    object! {"swept"=>matches!(choice, Start::Register{sweep:true,..}),
    "mark"=>mark,"said"=>said}
}

use squeal_text::{
    daemon::Daemon,
    decode::{list, texts},
    zone::UTC,
};

fn registration<'a>(
    header: &'a Header,
    known: &'a [Failure],
    worktree: &'a JsString,
) -> Registration<'a> {
    Registration {
        header,
        known,
        more: Default::default(),
        worktree,
        now: 90000.,
        code: None,
        lint: None,
        ignored_config: &[],
    }
}

fn summary(row: &Value, d: &Display) -> Value {
    let h = Header::decode(&row["header"], true).unwrap();
    let known = list(&row["known"], "known", Failure::decode).unwrap();
    let worktree = "w".into();
    let config = squeal_text::detail::config::ConfigView::decode(row, "registration").unwrap();
    let ignored =
        squeal_text::detail::config::ignored_config_lines(&config, d.command, &"1".into());
    let r = Registration {
        code: row["code"].as_js_str(),
        lint: row["lint"].as_js_str(),
        ignored_config: &ignored,
        ..registration(&h, &known, &worktree)
    };
    let warning = match &h.daemon {
        Some(Daemon::Down(down)) => Some(not_validated(down, d.command, h.restarts()).unwrap()),
        _ => None,
    };
    object! {
        "registration"=>r.render(d,row["max"].as_i64().unwrap() as usize).unwrap(),
        "status"=>r.status(d).unwrap(),
        "reason"=>(!known.is_empty()).then(||known_failures_reason(&h,&known).unwrap()),
        "suite"=>full_suite_reason(&h,d.command, false),
        "told"=>h.told(true),
        "mark"=>h.registration_mark(Some(&object!{"startingSince"=>7})),
        "slow"=>h.slow_mark(),
        "groups"=>h.group_mark(),
        "warning"=>warning
    }
}

fn news(row: &Value, d: &Display) -> Value {
    let h = Header::decode(&row["header"], true).unwrap();
    let v = &row["input"];
    let n = News {
        counts_owed: v.get("countsOwed").is_some(),
        commit_changed: v["commitChanged"].as_bool() == Some(true),
        saw_edit: v["sawEdit"]["queued"].as_i64().map(|n| n as usize),
        own: v.get("ownEdits").map(|o| Own {
            files: o["files"].as_i64().unwrap() as usize,
            owed: o["owed"].as_i64().unwrap() as usize,
            unknown: o["unknown"].as_i64().unwrap_or_default() as usize,
            since: o["since"].as_i64(),
        }),
        ..Default::default()
    };
    let p = h.parts(d, Some(n)).unwrap();
    object! {"line"=>p.line,"tiers"=>p.tiers,"shown"=>p.shows_own}
}

#[test]
fn quiet_or_withdrawn_evidence_cannot_back_current_counts_or_a_coverage_warning() {
    let v = object! {"revision"=>3,"testFileCounts"=>object!{"current"=>1,"pending"=>0,"unknown"=>0,"stale"=>0}};
    assert!(Header::decode(&v, false).is_err());
    let c = "sq".into();
    let mut coverage = Coverage {
        enabled: true,
        fresh_complete_listing: false,
        changed_existing: &[
            "a.ts".into(),
            "b.ts".into(),
            "z/dist/x.py".into(),
            "x.md".into(),
            "lost.py".into(),
            "a.ts".into(),
        ],
        already_told: &["b.ts".into()],
        closures: &[Some(&["lost.py".into()])],
    };
    let read = |view: &Coverage<'_>| warning(true, None, false, &c, view).unwrap();
    assert!(read(&coverage).line.is_none());
    coverage.fresh_complete_listing = true;
    let warn = read(&coverage);
    assert_eq!(warn.append_uncovered, vec![JsString::from("a.ts")]);
    let text = warn
        .append(|max| {
            assert_eq!(
                max + 1 + warn.line.as_ref().unwrap().len_utf16(),
                MESSAGE_CAP
            );
            Some("delta".into())
        })
        .unwrap();
    assert_eq!(
        text,
        "delta\nNo result for a.ts: no test Squeal runs reads it. Run whatever tests it yourself."
    );
    let h = Header::decode(
        &object! {"revision"=>3,"daemon"=>object!{"state"=>"down","since"=>Value::Null}},
        false,
    )
    .unwrap();
    let Some(Daemon::Down(d)) = &h.daemon else {
        panic!()
    };
    let warn = warning(true, Some(d), false, &c, &coverage).unwrap();
    assert!(warn.append_uncovered.is_empty());
    assert_eq!(
        warn.append(|_| None).unwrap(),
        "SQUEAL · Not validated: no daemon is running; any change this call made has no result."
    );
    coverage.closures = &[None];
    assert!(read(&coverage).line.is_none());
}
fn changes(row: &Value, d: &Display) -> Value {
    let mut h = Header::decode(&row["header"], true).unwrap();
    let input = &row["input"];
    h.with_told_start(&input["prior"], 90000, None);
    let ids: Vec<_> = input["now"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|k| k["id"].as_js_str().unwrap().clone())
        .collect();
    let changes = h
        .changes(
            d,
            Boundary {
                stop: input["stop"].as_bool().unwrap_or(true),
                transitions: input["transitions"].as_bool().unwrap_or(false),
                rest: match input["rest"]["kind"].as_str() {
                    Some("quiet") => Rest::Quiet,
                    Some("overdue") => Rest::Overdue,
                    _ => Rest::None,
                },
                prior_live: &input["prior"],
                prior_holds: &input["before"],
                hold_ids: &ids,
                alone: false,
                queued: 2,
                running: 1,
            },
        )
        .unwrap();
    let text = (changes.holds.is_some() || changes.liveness.is_some()).then(|| {
        h.context(
            d,
            News::default(),
            false,
            &changes,
            Headline::default(),
            None,
        )
        .unwrap()
    });
    object! {
        "forgetRest"=>changes.forget_rest,
        "mark"=>changes.liveness,
        "holds"=>changes.holds.unwrap_or_else(||"keep".into()),
        "text"=>text
    }
}
