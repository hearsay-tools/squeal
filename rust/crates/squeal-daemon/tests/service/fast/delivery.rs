use super::*;

impl Case {
    pub(super) fn fail(&self) {
        let h = self.handle();
        h.request_groups(&["suite"], end()).unwrap();
        wait(|| h.last().is_ok_and(|o| o.notifications > 0 && !o.running));
    }
    pub(super) fn poll(&self, token: squeal_hooks::WaitId) -> Reply {
        let mut h = prepare("main", None);
        h.action = Action::Poll(token);
        self.request(h)
    }
    fn handed(&self, g: &Generation) -> Reply {
        let mut h = stop("main", Event::Settle);
        let Action::Prepare(mut p) = h.action else {
            unreachable!()
        };
        p.generation = Some(g.clone());
        h.action = Action::PrepareHanded(p);
        self.request(h)
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn required_failure_during_record_grace_is_news_not_an_open_group_hold() {
    let c = Case::new(Harness::ClaudeCode, REQUIRED, RED);
    c.open("main");
    let Reply::Pending { wait, .. } = still(|| c.main(false)) else {
        panic!("expected record grace")
    };
    c.fail();
    let mut reply = c.poll(wait);
    for accepted in [false, true] {
        let Reply::Answer {
            report: Some(id),
            answer: Answer::Context(text),
            ..
        } = reply
        else {
            panic!("{:?}", reply.encode())
        };
        assert!(text.as_str().unwrap().contains("red"));
        assert_eq!(c.turn("main").unwrap().0.holds, 0);
        c.vote("main", id, accepted);
        reply = still(|| c.main(true));
    }
    for _ in 0..2 {
        assert!(
            matches!(
                reply,
                Reply::Answer {
                    answer: Answer::Silent,
                    report: None,
                    ..
                }
            ),
            "{:?}",
            reply.encode()
        );
        reply = still(|| c.main(false));
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn pi_empty_handed_debt_is_neither_silent_payment_nor_a_second_header() {
    let c = Case::new(Harness::Pi, r#""stop":{"requireFullSuite":false}"#, RED);
    let g = c.open("main");
    for accepted in [false, true] {
        let reply = c.handed(&g);
        let Reply::Answer {
            report: Some(id),
            answer: Answer::Report(None),
            ..
        } = reply
        else {
            panic!("{:?}", reply.encode())
        };
        c.vote("main", id, accepted);
    }
    for _ in 0..2 {
        let reply = c.handed(&g);
        assert!(
            matches!(
                reply,
                Reply::PiAnswer {
                    registration: squeal_hooks::PiRegistration::Cleared,
                    report: None,
                    answer: Answer::Report(None),
                    ..
                }
            ),
            "{:?}",
            reply.encode()
        );
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn pi_lost_report_and_stale_verdict_cannot_pay_new_turn_or_generation() {
    let c = Case::new(Harness::Pi, r#""stop":{"requireFullSuite":false}"#, RED);
    let mut g = c.open("main");
    for replace in [false, true] {
        let Reply::Answer {
            report: Some(report),
            ..
        } = c.handed(&g)
        else {
            panic!("expected debt")
        };
        if replace {
            // Start replaces a generation, unlike an in-turn lookup.
            let hook = Hook {
                harness: c.who,
                session: "s".into(),
                agent: "main".into(),
                action: Lifecycle::Open {
                    process: None,
                    origin: Origin::Start {
                        source: Some("resume".into()),
                    },
                },
            };
            let value =
                c.f.service
                    .dispatch(
                        Request::HookLifecycle {
                            root: c.f.settings.root.clone(),
                            hook,
                        },
                        end(),
                    )
                    .unwrap();
            let LifecycleReply::Opened(next) = LifecycleReply::decode(&value).unwrap() else {
                panic!()
            };
            assert!(next != g);
            g = next;
        } else {
            c.act("main", settlement::Action::Prompt);
        }
        let mut h = prepare("main", None);
        h.action = Action::Verdict {
            report,
            accepted: true,
        };
        assert_eq!(c.refused(h), Refusal::Conflict);
    }
    let Reply::Answer {
        report: Some(id), ..
    } = c.handed(&g)
    else {
        panic!("lost new debt")
    };
    c.vote("main", id, true);
    assert!(matches!(c.handed(&g), Reply::PiAnswer { report: None, .. }));
}
