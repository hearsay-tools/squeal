use super::*;

impl Case {
    fn fail(&self) {
        let h = self.handle();
        h.request_groups(&["suite"], end()).unwrap();
        wait(|| h.last().is_ok_and(|o| o.notifications > 0 && !o.running));
    }
    fn poll(&self, token: squeal_hooks::WaitId) -> Reply {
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
    let Reply::Pending { wait, .. } = c.main(false) else {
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
        reply = c.main(true);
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
        reply = c.main(false);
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
