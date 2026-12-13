use super::*;
use squeal_hooks::{
    Answer,
    shell::{self, Call, Fault, Input, Location, Options, Port, Roots, Stream},
    stop::Reason,
};
use squeal_json::{JsString as J, object};

struct Host {
    answer: Option<Answer>,
    out: Vec<u8>,
}
impl Roots for Host {
    fn locate(&mut self, _: &J) -> Option<Location> {
        Some(Location {
            root: "/repo".into(),
            common_dir: "/repo/.git".into(),
        })
    }
    fn get(&mut self, _: &J) -> Option<Location> {
        None
    }
    fn set(&mut self, _: &J, _: &Location) {}
    fn forget(&mut self, _: &J) {
        panic!()
    }
}
impl Port for Host {
    type Report = ();
    fn end_session(&mut self, _: &Input, _: &[Location]) -> Result<(), Fault> {
        panic!()
    }
    fn decide(&mut self, _: &Call) -> (Result<Answer, Fault>, Option<()>) {
        (Ok(self.answer.take().unwrap()), None)
    }
    fn elapsed_ms(&self) -> u64 {
        0
    }
    fn write(&mut self, stream: Stream, bytes: &[u8], _: Option<u32>) -> bool {
        assert!(matches!(stream, Stream::Out));
        self.out.extend_from_slice(bytes);
        true
    }
    fn verdict(&mut self, _: (), _: bool) {
        panic!()
    }
    fn close(&mut self) {}
    fn sent(&mut self) {}
}
fn host(h: Harness, answer: Answer) -> String {
    let mut host = Host {
        answer: Some(answer),
        out: vec![],
    };
    let mut options = Options::new(h, "sq".into(), |_| None);
    options.skill = Some("/never/on/stop".into());
    let input = concat!(
        r#"{"cwd":"/repo","#,
        r#""session_id":"s","#,
        r#""hook_event_name":"Stop","#,
        r#""conversationId":"s","#,
        r#""hookEventName":"Stop"}"#,
    );
    assert_eq!(shell::run("stop", input, &options, &mut host), 0);
    assert!(host.answer.is_none());
    String::from_utf8(host.out).unwrap()
}

fn registration(
    name: &str,
    code: Option<&J>,
    lint: Option<&J>,
    d: &Display,
    max: usize,
) -> Result<J> {
    use squeal_hooks::header::{Failure, RecordedHeader, RecordedRegistration};
    use squeal_json::{Value, array};
    let group = |name: &str, current: i64| {
        object! {
            "name"=>name, "at"=>"manual", "quietMs"=>0, "after"=>array![],
            "testFiles"=>1, "current"=>current, "currentAt"=>(current > 0).then_some(1),
            "notRun"=>1-current, "pending"=>0, "activity"=>Value::Null
        }
    };
    let h = RecordedHeader::decode(&object! {
        "revision"=>1,"groupTiers"=>array![group("suite",1),group(name,0)],
        "testFileCounts"=>object!{"current"=>1,"pending"=>0,"stale"=>0,"unknown"=>1}
    })
    .unwrap();
    let failure = Failure::decode(
        &object! {
            "check"=>object!{"kind"=>"test","project"=>"","testPath"=>"x.ts","fullName"=>"case0"},
            "validity"=>"current", "observedAt"=>1, "summary"=>"x".repeat(300),
            "location"=>Value::Null, "recordedUnknown"=>true
        },
        "failure",
    )
    .unwrap();
    RecordedRegistration {
        header: &h,
        known: &[failure],
        worktree: &"w".into(),
        now: 90000.,
        code,
        lint,
        ignored_config: &[],
    }
    .render_complete(d, max)
    .map_err(|_| rusqlite::Error::InvalidQuery)
}

fn assert_host(h: Harness, answer: Answer, text: &J, block: bool) {
    use Harness::*;
    if matches!(h, Pi | OpenCode) {
        assert!(answer == Answer::Report(Some(text.clone())));
        return;
    }
    let expected = match h {
        ClaudeCode if !block => {
            object! {"hookSpecificOutput"=>object!{"hookEventName"=>"Stop","additionalContext"=>text}}
        }
        Antigravity => object! {"decision"=>"continue","reason"=>text},
        _ => object! {"decision"=>"block","reason"=>text},
    };
    let reply = squeal_hooks::Reply::Answer {
        generation: Some(squeal_hooks::Generation(format!("g{}", "a".repeat(32)))),
        report: None,
        answer,
    };
    let squeal_hooks::Reply::Answer { answer, .. } =
        squeal_hooks::Reply::decode(&reply.encode().unwrap()).unwrap()
    else {
        panic!()
    };
    assert_eq!(host(h, answer), squeal_json::to_string(&expected));
}

#[test]
fn full_suite_reserves_the_whole_policy_before_rendering_news() {
    Rig::new().inspect(false, |f, s, _| {
        let d = Display {
            command: &"sq".into(),
            zone: &UTC,
        };
        let mut r = report(f, true);
        r.reasons = vec![Reason::FullSuite];
        let code = J::from("Complexity: 0 functions over 20; `sq code` lists them.");
        let lint = J::from("Lint: one finding; `sq lint`");
        for (h, cap) in [(Harness::Codex, 8000), (Harness::Antigravity, 10000)] {
            for (code, lint) in [
                (None, None),
                (Some(&code), None),
                (Some(&code), Some(&lint)),
            ] {
                // 196: the complete compact disclosure needs 516 units besides
                // the manual name, plus one newline for each visible side.
                let sides = [code, lint]
                    .into_iter()
                    .flatten()
                    .map(|l| l.len_utf16() + 1)
                    .sum::<usize>();
                let limit = cap - 156 - 516 - sides;
                // 234: the brief form needs 305 units plus the same sides.
                let brief = cap - 156 - 305 - sides;
                for n in [limit, limit + 1, limit + 156, brief, brief + 1] {
                    let name = format!("{}{}", "🌍".repeat(n / 2), "w".repeat(n % 2));
                    let render = |max| registration(&name, code, lint, &d, max);
                    let bare = render(cap).unwrap();
                    let unguarded = stop_text::fast(&r, f, s, &d, Some(&bare)).unwrap();
                    if n <= limit + 156 {
                        assert_eq!(unguarded.len_utf16(), cap + n - limit);
                    }
                    let admitted = stop_text::admit_fast(h, &r, f, s, &d, |room| {
                        assert_eq!(room, cap - 156);
                        render(room)
                    });
                    if unguarded.len_utf16() > cap {
                        // Even a renderer that ignores its room cannot spend this view.
                        assert!(stop_text::admit_fast(h, &r, f, s, &d, |_| Ok(bare)).is_err());
                        if h == Harness::Codex && n == limit + 1 {
                            let clipped = host(h, Answer::Block(unguarded.clone()));
                            assert!(clipped.contains("cut to fit") && !clipped.contains("sq why"));
                        }
                    }
                    if n > brief {
                        assert!(admitted.is_err());
                        continue;
                    }
                    let expected =
                        stop_text::fast(&r, f, s, &d, Some(&render(cap - 156).unwrap())).unwrap();
                    if n == brief {
                        assert_eq!(expected.len_utf16(), cap);
                    }
                    let text = expected.as_str().unwrap();
                    assert!(
                        text.contains("sq run --all") && text.contains("workspace not confirmed")
                    );
                    assert!(text.contains(&format!("`sq run {name} --wait 60000`")));
                    for line in [code, lint].into_iter().flatten() {
                        assert!(text.contains(line.as_str().unwrap()));
                    }
                    assert!(text.contains(if n == limit {
                        "Not shown: 1 more known failure"
                    } else {
                        "Omitted failures: 1 (1 test)."
                    }));
                    assert!(text.ends_with("Full output: sq why 'x.ts > case0'"));
                    assert_host(h, admitted.unwrap(), &expected, true);
                }
            }
        }
    });
}

#[test]
fn stopped_notice_uses_the_right_separator_and_only_capped_hosts_reduce_room() {
    use Harness::*;
    Rig::new().inspect(true, |f, s, d| {
        let mut r = report(f, true);
        for block in [false, true] {
            if block {
                r.reasons.push(Reason::FullSuite);
            }
            let small = stop_text::fast(&r, f, s, d, Some(&"x".into())).unwrap();
            assert!(small.as_str().unwrap().contains("stopped by request"));
            for h in [ClaudeCode, Codex, Antigravity, Pi, OpenCode] {
                let room = match h {
                    Codex => 8001 - small.len_utf16(),
                    Antigravity => 10001 - small.len_utf16(),
                    _ => 10000,
                };
                let body = js!["🌍", "x".repeat(room - 2)];
                let text = stop_text::fast(&r, f, s, d, Some(&body)).unwrap();
                let answer = stop_text::admit_fast(h, &r, f, s, d, |given| {
                    assert_eq!(given, room);
                    Ok(body.clone())
                })
                .unwrap();
                assert_host(h, answer, &text, block);
                let preview = js!["headline\n", "x".repeat(9991)];
                let first = stop_text::admit_first(h, &r, f, s, d, |given| {
                    assert_eq!(given, room);
                    Ok(preview.clone())
                })
                .unwrap();
                let full = stop_text::fast(&r, f, s, d, Some(&preview)).unwrap();
                match h {
                    Codex => assert!(first == Answer::Block(full)),
                    Antigravity => assert!(first == Answer::Continue(full)),
                    _ => assert_host(h, first, &full, block),
                }
                assert!(stop_text::admit_fast(h, &r, f, s, d, |_| Ok(js![body, "!"])).is_err());
            }
        }
    });
}

#[test]
fn policy_only_uses_status_and_never_renders_registration() {
    Rig::new().inspect(false, |f, s, d| {
        let r = report(f, false);
        assert!(r.count_hold);
        let text = stop_text::fast(&r, f, s, d, None).unwrap();
        let h = Harness::Codex;
        let answer = stop_text::admit_fast(h, &r, f, s, d, |_| panic!()).unwrap();
        assert_host(h, answer, &text, true);
        let d = Display {
            command: &"x".repeat(4000).into(),
            zone: &UTC,
        };
        assert!(stop_text::admit_fast(h, &r, f, s, &d, |_| panic!()).is_err());
        let shorter = Display {
            command: &"x".repeat(2000).into(),
            zone: &UTC,
        };
        let status = stop_text::fast(&r, f, s, &shorter, None).unwrap();
        assert!(status.len_utf16() > 8000);
        assert!(
            stop_text::admit_first(h, &r, f, s, &shorter, |_| panic!()).unwrap()
                == Answer::Block(status)
        );
        let r = report(f, true);
        assert!(stop_text::admit_fast(h, &r, f, s, &d, |_| panic!()).is_err());
        let preview = J::from("b".repeat(10_000));
        let answer = stop_text::admit_first(h, &r, f, s, &d, |room| {
            assert_eq!(room, 0);
            Ok(preview.clone())
        })
        .unwrap();
        assert!(answer == Answer::Block(stop_text::fast(&r, f, s, &d, Some(&preview)).unwrap()));
        assert!(matches!(
            stop_text::admit_first(h, &r, f, s, &d, |_| Err(
                rusqlite::Error::QueryReturnedNoRows
            )),
            Err(rusqlite::Error::QueryReturnedNoRows)
        ));
    });
}

#[test]
fn news_alone_has_no_primer_and_must_survive_the_shell_even_below_the_cap() {
    Rig::new().inspect(false, |f, s, d| {
        let mut r = report(f, true);
        r.reasons.clear();
        r.count_hold = false;
        for (h, room) in [(Harness::Codex, 8000), (Harness::Antigravity, 10000)] {
            let news = js!["SQUEAL · ", J::from_utf16(vec![0xd800]), " 🧪"];
            let answer = stop_text::admit_fast(h, &r, f, s, d, |given| {
                assert_eq!(given, room);
                Ok(news.clone())
            })
            .unwrap();
            assert_host(h, answer, &news, false);
            for body in [
                J::new(),
                js!["x".repeat(room), "\n\n"],
                js![news, "\n\n"],
                js!["\n\n", squeal_hooks::header::OPENING],
            ] {
                assert!(stop_text::admit_fast(h, &r, f, s, d, |_| Ok(body.clone())).is_err());
                assert!(stop_text::admit_first(h, &r, f, s, d, |_| Ok(body)).is_err());
            }
        }
    });
}
