use super::protocol::{closed, raw, request};
use super::*;
use squeal_daemon::socket::native::{
    Leave, Operation as Op, Prior, Reply as Response, Route, Stamp,
};
use squeal_hooks::{
    Action, Answer, Event, Generation, Harness, Hook, Prepare, Reply as H, ReportId, WaitId,
};
use squeal_json::{Value, array};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

#[path = "native/checks.rs"]
mod checks;
#[path = "native/private.rs"]
mod private;

fn prepare(event: Event) -> Hook {
    Hook {
        harness: Harness::ClaudeCode,
        session: "session".into(),
        agent: if matches!(event, Event::SubagentStop { .. }) {
            "child"
        } else {
            "main"
        }
        .into(),
        action: Action::Prepare(Box::new(Prepare {
            generation: None,
            started_ms: 123,
            process: None,
            command: "squeal".into(),
            skill: None,
            event,
        })),
    }
}

fn prompt() -> Hook {
    prepare(Event::Prompt { interactive: true })
}
fn child(fork: bool) -> Hook {
    prepare(Event::SubagentStop { active: true, fork })
}
fn slow() -> Hook {
    prepare(Event::StopSlow { guarded: false })
}
fn generation() -> Generation {
    Generation(format!("g{}", "ab".repeat(16)))
}
fn history() -> String {
    format!("h{}", "de".repeat(16))
}
fn stamp(child: bool) -> Stamp {
    Stamp {
        generation: generation(),
        turn: u64::MAX,
        leave: child.then(|| Leave {
            at: 123,
            nonce: "ef".repeat(16),
        }),
    }
}
fn admit(prior: Prior) -> Op {
    Op::Admit {
        engine: None,
        prior,
    }
}
fn success(route: Route, reply: H) -> Response {
    Response::Hook { route, reply }
}
fn pending(id: &str) -> H {
    H::Pending {
        wait: WaitId(format!("w{}", id.repeat(16))),
        retry_ms: 5,
    }
}
fn vote(accepted: bool) -> Hook {
    let mut hook = prompt();
    hook.action = Action::Verdict {
        report: ReportId(format!("r{}", "cd".repeat(16))),
        accepted,
    };
    hook
}

struct Desk(Settings, AtomicUsize);
impl Handler for Desk {
    fn handle(&self, req: Request, _: Instant) -> Reply {
        self.1.fetch_add(1, SeqCst);
        let Request::Native { settings, op, hook } = req else {
            return Err(Refusal::Invalid);
        };
        if settings != self.0 {
            return Err(Refusal::Conflict);
        }
        let reply = match &op {
            Op::Preflight => Response::Prelude {
                eligible: true,
                stamp: None,
            },
            Op::Leave | Op::RecordWait => Response::Prelude {
                eligible: false,
                stamp: Some(stamp(op == Op::Leave)),
            },
            Op::Admit {
                engine,
                prior: Prior::Expected(s),
            } => {
                assert!(*s == stamp(hook.agent == "child"));
                let route = engine
                    .clone()
                    .map_or_else(|| Route::History(history()), Route::Engine);
                success(route, pending("ab"))
            }
            Op::Control { epoch } => {
                let reply = match &hook.action {
                    Action::Poll(_) => pending("cd"),
                    Action::Cancel(id) => H::Cancelled(id.clone()),
                    // Deliberately change the vote behind the desk's encoder.
                    Action::Verdict { report, accepted } => {
                        return Ok(
                            object! {"native" => array!["control",epoch,H::Verdict {report: report.clone(), accepted: !accepted}.encode()?]},
                        );
                    }
                    _ => return Err(Refusal::Invalid),
                };
                success(Route::History(epoch.clone()), reply)
            }
            _ => return Err(Refusal::Invalid),
        };
        reply.encode(&op, &hook)
    }
}

#[test]
fn preflight_reaches_the_change_lane_at_tag_twelve() {
    let (tmp, scratch, lock) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let settings = settings_for(root.to_str().unwrap());
    let server = Server::bind(
        &scratch,
        &lock,
        Arc::new(Desk(settings.clone(), AtomicUsize::new(0))),
    )
    .unwrap();
    server.ready();
    let owner = ping(&scratch, soon()).unwrap();
    let ask = |op: Op, hook: Hook| {
        let value = call(
            &scratch,
            &owner,
            &Request::Native {
                settings: settings.clone(),
                op: op.clone(),
                hook: hook.clone(),
            },
            soon(),
        )
        .unwrap()?;
        Response::decode(&op, &hook, &value)
    };
    assert!(
        ask(Op::Preflight, prompt())
            == Ok(Response::Prelude {
                eligible: true,
                stamp: None
            })
    );
    for (op, hook, engine) in [
        (Op::Leave, child(false), Some("cd".repeat(16))),
        (Op::RecordWait, slow(), None),
    ] {
        let Response::Prelude {
            eligible: false,
            stamp: Some(s),
        } = ask(op.clone(), hook.clone()).unwrap()
        else {
            panic!()
        };
        assert!(s == stamp(op == Op::Leave));
        let route = engine
            .clone()
            .map_or_else(|| Route::History(history()), Route::Engine);
        assert!(
            ask(
                Op::Admit {
                    engine,
                    prior: Prior::Expected(s)
                },
                hook
            ) == Ok(success(route, pending("ab")))
        );
    }
    let control = Op::Control { epoch: history() };
    let mut hook = slow();
    hook.action = Action::Poll(WaitId(format!("w{}", "ab".repeat(16))));
    assert!(
        ask(control.clone(), hook.clone()) == Ok(success(Route::History(history()), pending("cd")))
    );
    let id = WaitId(format!("w{}", "cd".repeat(16)));
    hook.action = Action::Cancel(id.clone());
    assert!(ask(control.clone(), hook) == Ok(success(Route::History(history()), H::Cancelled(id))));
    assert!(ask(control, vote(true)) == Err(Refusal::Invalid));
    server.close().unwrap();
}

#[test]
fn malformed_or_foreign_packets_do_not_reach_the_desk() {
    let (tmp, scratch, lock) = fixture();
    let (other, _) = initialized();
    let root = tmp.path().canonicalize().unwrap();
    let desk = Arc::new(Desk(
        settings_for(root.to_str().unwrap()),
        AtomicUsize::new(0),
    ));
    let server = Server::bind(&scratch, &lock, desk.clone()).unwrap();
    server.ready();
    let packet = |tag, path: &std::path::Path, op| {
        request(
            tag,
            VERSION,
            scratch.clone_id(),
            server.incarnation(),
            3000,
            array![
                path.to_str().unwrap(),
                "/home",
                "/git",
                "/node",
                "/bundle",
                array![],
                op
            ],
        )
    };
    let reject = |bytes: Vec<u8>| {
        let mut stream = raw(&scratch);
        stream.write_all(&bytes).unwrap();
        closed(&mut stream);
    };
    let h = prompt().encode().unwrap();
    let flight = array!["preflight", h.clone()];
    for tag in [9, 10, 11] {
        reject(packet(tag, &root, flight.clone()));
    }
    reject(packet(
        12,
        &other.path().canonicalize().unwrap(),
        flight.clone(),
    ));
    reject(packet(12, &root.join("."), flight));
    for op in [
        array!["leave", child(true).encode().unwrap()],
        array!["recordWait", h.clone()],
        array!["privateVerdict", vote(true).encode().unwrap()],
        array!["control", history(), h.clone()],
        array!["control", "de".repeat(16), vote(false).encode().unwrap()],
        array!["admit", history(), "missing", h.clone()],
        array![
            "admit",
            Value::Null,
            "missing",
            object! {"fresh" => true},
            h.clone()
        ],
        array!["admit", Value::Null, Value::Null, h.clone()],
        array!["preflight", super::hooks::end().encode().unwrap()],
        array!["preflight", array![2, "codex", "s", "main", h[4].clone()]],
    ] {
        reject(packet(12, &root, op));
    }
    for turn in [
        "+1".into(),
        "01".into(),
        "-1".into(),
        "18446744073709551616".into(),
        Value::Int(0),
        Value::Null,
    ] {
        reject(packet(
            12,
            &root,
            array![
                "admit",
                Value::Null,
                array![generation().0, turn, Value::Null],
                h.clone()
            ],
        ));
    }
    assert_eq!(desk.1.load(SeqCst), 0);
    server.close().unwrap();
}
