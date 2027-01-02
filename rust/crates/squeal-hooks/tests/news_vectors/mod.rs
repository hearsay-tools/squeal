//! Read the same D9 bytes the production TypeScript drift test pins.
use squeal_hooks::news::*;
use squeal_json::{JsString, Value, parse};
use squeal_text::decode::number;

fn text(v: &Value) -> JsString {
    v.as_js_str().unwrap().clone()
}
fn optional(v: &Value) -> Option<JsString> {
    (!v.is_null()).then(|| text(v))
}
fn rows(v: &Value) -> &[Value] {
    if v.is_null() {
        &[]
    } else {
        v.as_array().unwrap()
    }
}
fn outcome(v: &Value) -> Outcome {
    match v.as_str().unwrap() {
        "pass" => Outcome::Pass,
        "fail" => Outcome::Fail,
        "skip" => Outcome::Skip,
        "unknown" => Outcome::Unknown,
        _ => panic!(),
    }
}
fn kind(v: &Value) -> Kind {
    match v.as_str().unwrap() {
        "pass-to-fail" => Kind::PassToFail,
        "first-seen-fail" => Kind::FirstSeenFail,
        "fail-changed" => Kind::FailChanged,
        "fail-to-pass" => Kind::FailToPass,
        "to-unknown" => Kind::ToUnknown,
        "fail-retired" => Kind::FailRetired,
        _ => panic!(),
    }
}
fn check(v: &Value) -> CheckId {
    CheckId::decode(v, "check").unwrap()
}
fn obs(v: &Value) -> Observation {
    Observation {
        outcome: outcome(&v["outcome"]),
        fingerprint: optional(&v["fingerprint"]),
    }
}
fn views(v: &Value) -> Vec<View> {
    rows(v)
        .iter()
        .map(|x| View {
            check: check(&x["check"]),
            seen: obs(x),
            told_at: x["toldAt"].as_i64().unwrap(),
        })
        .collect()
}
fn state(v: &Value) -> State {
    let history = rows(&v["history"])
        .iter()
        .map(|h| History {
            kind: kind(&h["kind"]),
            from: (!h["from"].is_null()).then(|| outcome(&h["from"])),
            to: Observation {
                outcome: outcome(&h["to"]),
                fingerprint: optional(&h["toFingerprint"]),
            },
            at: 0,
        })
        .collect();
    State {
        check: check(&v["check"]),
        seen: obs(v),
        validity: Validity::decode(&v["validity"], "validity").unwrap(),
        observed_at: v["observedAt"].as_i64(),
        summary: optional(&v["summary"]),
        evidence: evidence(v),
        history,
        baseline: optional(&v["baselineFingerprint"]),
        born: v["born"].as_i64(),
    }
}
fn evidence(v: &Value) -> Evidence {
    let o = &v["origin"];
    let commit = optional(&o["commit"]);
    let origin = match o["kind"].as_str().unwrap() {
        "own" => Origin::Own,
        "inherited" => Origin::Inherited {
            worktree: text(&o["worktreeId"]),
            root: (o["worktreeId"].as_str() == Some("peer")).then(|| "/repo/peer".into()),
            commit,
        },
        "imported" => Origin::Imported {
            id: text(&o["importId"]),
            source: (o["importId"].as_str() == Some("ci")).then(|| "CI run 42".into()),
            commit,
        },
        _ => panic!(),
    };
    let f = &v["facts"];
    let before = &f["beforeEdits"];
    let commit = optional(&before["commit"]);
    let before = before["outcome"].as_str().map(|b| match b {
        "none" => BeforeEdits::Missing { commit },
        "pass" => BeforeEdits::Passed,
        "fail" => BeforeEdits::Failed {
            worktree: text(&before["worktreeId"]),
            root: optional(&before["worktreeRoot"]),
            commit,
        },
        _ => panic!(),
    });
    let location = (!v["location"].is_null())
        .then(|| SourceLocation::decode(&v["location"], "location").unwrap());
    let frame = (!f["testFileFrame"].is_null()).then(|| Frame {
        thrown: location.clone().unwrap(),
        caller: TestFileFrame::decode(&f["testFileFrame"], "frame").unwrap(),
    });
    let recent = if f["loadAverage"].is_null() {
        vec![]
    } else {
        vec![RecentResult {
            failed: true,
            load: Some(number(&f["loadAverage"], "load").unwrap()),
            worktree: text(&o["worktreeId"]),
        }]
    };
    let closure = f["changesInClosure"].as_array().map(|paths| Closure {
        paths: paths.iter().map(text).collect(),
        peer_key: None,
    });
    let note = &f["flaky"];
    let flaky = (!note.is_null()).then(|| Flaky {
        key: note["key"].as_str().unwrap().into(),
        recovered: note["to"].as_str() == Some("pass"),
        no_earlier_pass: note["noEarlierPass"].as_bool() == Some(true),
    });
    let retry = (!f["retry"].is_null()).then(|| PassedRetry {
        key: "k".into(),
        run: "r".into(),
        reason: RetryReason::decode(&f["retry"]["reason"], "retry").unwrap(),
    });
    Evidence {
        unproved: false,
        unsaved: None,
        origin,
        before,
        location,
        frame,
        recent,
        closure,
        flaky,
        retry,
        worktree: "wt".into(),
        runner: None,
        setup_current: true,
        waits_for_edit: false,
        current_key: Some("k".into()),
        result_key: Some("k".into()),
        current_run: Some("r".into()),
    }
}

#[test]
fn ordered_news_effects_and_utf16_match_typescript() {
    let roots = TempRoots::new(&["/fixture/tmp"]);
    let mut count = 0;
    for line in include_str!("../../../../../test/contracts/hooks-news/vectors.jsonl").lines() {
        let v = parse(line).unwrap();
        let input = &v["input"];
        let name = input["name"].as_str().unwrap();
        let states: Vec<_> = rows(&input["states"]).iter().map(state).collect();
        let changes = Changes {
            changed: rows(&input["changed"])
                .iter()
                .map(text)
                .chain(
                    states
                        .iter()
                        .filter_map(|s| s.evidence.closure.as_ref())
                        .flat_map(|c| c.paths.iter().cloned()),
                )
                .collect(),
            sees_every_change: true,
            ..Default::default()
        };
        let view = views(&input["view"]);
        let mark = input["mark"].as_i64().map(|mark| Mark { mark, at: 3 });
        let snapshot = Snapshot {
            roots: &roots,
            fresh: true,
            changes: Some(&changes),
            revision: input["revision"].as_i64().unwrap(),
            at: input["at"].as_i64().unwrap(),
            view: &view,
            states: &states,
            mark,
            high_mark: mark.map(|_| 4),
            passes: false,
        };
        let p = if input["peek"].as_bool() == Some(true) {
            plan(&snapshot, Some(&|e| e.kind == Kind::PassToFail))
        } else {
            plan(&snapshot, None)
        };
        assert_eq!(p.patch.writes, views(&v["writes"]), "{name}");
        assert_eq!(
            p.patch.removals,
            rows(&v["removals"]).iter().map(check).collect::<Vec<_>>(),
            "{name}"
        );
        assert_eq!(p.patch.advance, None, "{name}");
        let entries = rows(&v["entries"]);
        assert_eq!(p.entries.len(), entries.len(), "{name}");
        for (entry, expected) in p.entries.iter().zip(entries) {
            let [id, k, from, to, at, baseline, detail] = rows(expected) else {
                panic!("{name}")
            };
            assert_eq!(entry.check, &check(id), "{name}");
            assert_eq!(entry.kind, kind(k), "{name}");
            assert_eq!(
                entry.from,
                (!from.is_null()).then(|| outcome(from)),
                "{name}"
            );
            assert_eq!(
                entry.state.map(|s| s.seen.outcome),
                (!to.is_null()).then(|| outcome(to)),
                "{name}"
            );
            assert_eq!(entry.observed_at, at.as_i64().unwrap(), "{name}");
            assert_eq!(entry.baseline, baseline.as_bool().unwrap(), "{name}");
            if entry.kind == Kind::FailRetired {
                assert_eq!(entry.retired_fingerprint, detail.as_js_str(), "{name}");
            } else {
                assert_eq!(
                    entry.validity,
                    Some(Validity::decode(detail, "validity").unwrap()),
                    "{name}"
                );
            }
        }
        let context = Context {
            header: rows(&input["header"]).iter().map(text).collect(),
            ..Default::default()
        };
        assert_eq!(
            render(
                &p,
                &text(&input["command"]),
                input["max"].as_i64().unwrap() as usize,
                &context
            ),
            optional(&v["text"]),
            "{name}"
        );
        count += 1;
    }
    assert_eq!(count, 22);
}
