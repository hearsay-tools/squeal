//! 032-250: the 10k preview bounds news, not the recorded lines appended to it.
//! Codex cuts the assembled decision once, before the vote.
use super::*;
use squeal_daemon::stop_text;
use squeal_engine::outcomes::Outcome;
use squeal_hooks::{
    Answer, Reply,
    shell::{self, Call, Fault, Input, Location, Options, Port, Roots, Stream},
};
use squeal_json::{JsString, object, to_string};

const NEWS: &str = concat!(
    "SQUEAL · 1 check changed (1 test) at revision 1\n",
    "Revision 1: The daemon is stopped by request (`squeal stop`); a hook starts one at the next edit, ",
    "or run `squeal start`; results are as of revision 1. For a manual run across edits, ",
    "`squeal hold -- <command>` holds validation until the command exits.\n\n",
    "FAIL  [app] x > case\n      PASS -> FAIL, seen by Squeal's run at revision 1, stale\n",
    "      broken 💡\n\nFull output: squeal why '[app] x > case'\n\n",
    "Complexity threshold is now 22: 0 functions over; squeal code lists them.\n\n",
    "Lint: unknown: config failed 💡.\n",
);
const RECORDED: &str = "Recorded at revision 1; workspace not verified.";
const CUT: &str = "SQUEAL · cut to fit a Codex hook; `squeal status` has the rest.";

fn tail(padding: &str) -> String {
    format!("{RECORDED}
Awaiting dependency installation in pkg (`install 💡{padding}`).
Recorded failures: 1 failure (stale): [app] x > case (failed at revision 1).
Checks (excluding setup): 0 matched, 0 pending, 1 stale, 0 unknown. File-level subset: 0 matched, 0 pending, 0 stale, 0 unknown. Listed test files: 0 matched, 0 pending, 0 stale, 1 unknown. `squeal status` shows details.")
}

fn fixture(padding: String) -> (Rig, Pin, consumers::Pin) {
    let (r, p, c) = stale_failure();
    let root = r.root.clone();
    r.write(move |tx| {
        tx.execute(
            "INSERT INTO meta VALUES('awaiting-install.'||?1,'[\"pkg\"]'),('install-command.'||?1,?2)",
            (&root, format!("install 💡{padding}")),
        )?;
        Ok(())
    });
    (r, p, c)
}

fn check_view(r: &Rig, c: &consumers::Pin, outcome: Outcome) {
    r.read(|tx| {
        let told = c.view(tx)?.told(1).unwrap();
        assert_eq!(told.outcome, outcome);
        assert_eq!(
            told.fingerprint.as_deref(),
            (outcome == Outcome::Fail).then_some("A")
        );
        assert_eq!(c.turn(tx)?.holds, 0);
        Ok(())
    });
}

#[test]
fn recorded_tail_survives_the_preview_limit_and_only_the_host_cuts_the_block() {
    let news_units = NEWS.encode_utf16().count();
    for units in [
        8000 - news_units,
        8001 - news_units,
        9999,
        10000,
        10001,
        530000,
    ] {
        let n = units - tail("").encode_utf16().count();
        let pad = if units > 10001 {
            // Four bytes for two units. Only the complete frame exceeds the wire.
            "💡".repeat(n / 2) + &"x".repeat(n % 2)
        } else {
            "x".repeat(n)
        };
        let expected = tail(&pad);
        assert_eq!(expected.encode_utf16().count(), units);
        let (r, mut p, c) = fixture(pad);
        let full = format!("{NEWS}{expected}");
        let reason = match news_units + units {
            8000 => full,
            // At 8001 only the counts line has to go. The long tail cuts before install.
            8001 => format!("{}\n{CUT}", full.rsplit_once('\n').unwrap().0),
            _ => format!("{NEWS}{RECORDED}\n{CUT}"),
        };
        let output = to_string(&object! {"decision"=>"block", "reason"=>reason});
        let options = Options::new(Harness::Codex, "squeal".into(), |_| None);
        let input = concat!(
            r#"{"cwd":"/repo","#,
            r#""session_id":"s","#,
            r#""hook_event_name":"Stop"}"#,
        );
        for accept in [false, true] {
            let mut host = Host {
                rig: &r,
                pin: &mut p,
                consumer: &c,
                tail: &expected,
                output: &output,
                accept,
                wrote: false,
                voted: false,
            };
            assert_eq!(shell::run("stop", input, &options, &mut host), 0);
            assert!(host.wrote && host.voted);
            check_view(&r, &c, if accept { Outcome::Fail } else { Outcome::Pass });
        }
        quiet(&r, &p, &c);
    }
}

fn speech(
    call: &Call,
    s: Step<'_>,
    expected: &str,
) -> (JsString, squeal_daemon::settlement::Bundle) {
    let mut f = s.facts.unwrap();
    let lines =
        stop_text::recorded_lines(f.recorded.as_ref().unwrap(), &s.status, s.display).unwrap();
    assert_eq!(squeal_text::js::join(&lines, "\n").as_str(), Some(expected));
    let d = s.delta.unwrap();
    assert!(d.prepared.vote && d.missing.is_empty() && !d.forget_rest);
    let raw = d.prepared.text.unwrap();
    assert_eq!(raw.as_str().unwrap(), format!("{NEWS}{expected}"));
    let stop::Entry::Fast(mut fast) = stop::enter(
        call.harness,
        call.event,
        true,
        0,
        50,
        s.policy.unwrap().wait_ms,
    ) else {
        panic!()
    };
    assert_eq!(
        fast.poll(60, &f.view(None), &f.required(), &f.fast),
        stop::FastAction::PrepareNews { register: false }
    );
    f.fast.news = true;
    let stop::FastAction::Speak(report) = fast.poll(60, &f.view(None), &f.required(), &f.fast)
    else {
        panic!("lost Stop news")
    };
    assert!(report.news && !report.count_hold && report.reasons.is_empty());
    let text = stop_text::fast(&report, &f, &d.status, s.display, Some(&raw)).unwrap();
    assert!(text == raw);
    (text, d.prepared.bundle)
}

// The port supplies the Codex Block for Fast news. Exercise the
// real reply codec and shell, and settle the actual receipt on its verdict.
struct Host<'a> {
    rig: &'a Rig,
    pin: &'a mut Pin,
    consumer: &'a consumers::Pin,
    tail: &'a str,
    output: &'a str,
    accept: bool,
    wrote: bool,
    voted: bool,
}
impl Roots for Host<'_> {
    fn locate(&mut self, _: &JsString) -> Option<Location> {
        Some(Location {
            root: "/repo".into(),
            common_dir: "/repo/.git".into(),
        })
    }
    fn get(&mut self, _: &JsString) -> Option<Location> {
        None
    }
    fn set(&mut self, _: &JsString, _: &Location) {}
    fn forget(&mut self, _: &JsString) {
        panic!()
    }
}
impl Port for Host<'_> {
    type Report = ReportId;
    fn end_session(&mut self, _: &Input, _: &[Location]) -> Result<(), Fault> {
        panic!()
    }
    fn elapsed_ms(&self) -> u64 {
        0
    }
    fn decide(&mut self, call: &Call) -> (Result<Answer, Fault>, Option<ReportId>) {
        let r = self.rig;
        let lease = r.book.reserve(self.pin, end()).unwrap();
        let (text, bundle) = r
            .observe(
                self.consumer,
                Mode::RecordedStop(&r.env),
                stopped(),
                Plan::Both(news(Event::Stop, None)),
                |s| speech(call, s, self.tail),
            )
            .unwrap();
        let reply = Reply::Answer {
            generation: Some(self.consumer.generation().clone()),
            report: Some(r.book.offer(lease, bundle).unwrap()),
            answer: shell::stop_for_wire(call.harness, call.command, Answer::Block(text)),
        };
        let Reply::Answer { answer, report, .. } = Reply::decode(&reply.encode().unwrap()).unwrap()
        else {
            panic!()
        };
        (Ok(answer), report)
    }
    fn write(&mut self, stream: Stream, bytes: &[u8], bound: Option<u32>) -> bool {
        assert!(matches!(stream, Stream::Out) && !self.wrote);
        assert_eq!(bound, Some(shell::WRITE_BOUND_MS));
        assert_eq!(bytes, self.output.as_bytes());
        check_view(self.rig, self.consumer, Outcome::Pass);
        self.wrote = true;
        self.accept
    }
    fn verdict(&mut self, report: ReportId, accepted: bool) {
        assert!(self.wrote && !self.voted);
        assert_eq!(accepted, self.accept);
        let paid = self
            .rig
            .book
            .verdict(self.pin, &report, accepted, 61, end())
            .unwrap();
        assert_eq!(paid.is_some(), accepted);
        if let Some(paid) = paid {
            assert_eq!((paid.code, paid.lint), (Some(Ok(true)), Some(Ok(true))));
            *self.pin = paid.pin;
        }
        self.voted = true;
    }
}

#[test]
fn a_small_display_never_authorizes_a_partial_seed() {
    for unit in ["\"", "💡"] {
        let (r, _, original) = stale_failure();
        let ext = r.inputs(10, true);
        let key = Key::new(&r.root, "other", "main").unwrap();
        r.write(move |tx| {
            let save = |pad: &str| {
                tx.execute("UPDATE known_states SET summary=? WHERE check_id=1", [pad])?;
                let (facts, seed) = ext.read(tx, &key, Harness::Codex)?;
                let opened = consumers::open(tx, &key, &Origin::Start { source: None }, &facts)?;
                seed.save(tx, &opened)?;
                Ok(opened.consumer)
            };
            let size = || {
                tx.query_row(
                    "SELECT length(CAST(value AS BLOB)) FROM meta WHERE key LIKE 'dev.hook-seed:%'",
                    [],
                    |row| row.get::<_, u32>(0).map(|size| size as usize),
                )
            };
            tx.execute_batch("SAVEPOINT probe")?;
            save("x")?;
            let room = (1 << 20) - size()? + 1;
            tx.execute_batch("ROLLBACK TO probe")?;
            let bytes = to_string(&unit.into()).len() - 2;
            let pad = unit.repeat(room / bytes) + &"x".repeat(room % bytes);
            assert!(matches!(
                save(&format!("{pad}x")),
                Err(rusqlite::Error::InvalidQuery)
            ));
            assert!(matches!(size(), Err(rusqlite::Error::QueryReturnedNoRows)));
            tx.execute_batch("ROLLBACK TO probe; RELEASE probe")?;
            assert!(key.resolve(tx)?.is_none());
            let pin = save(&pad)?;
            assert_eq!(size()?, 1 << 20);
            assert!(context::owed(tx, &pin)?.is_some());
            assert_eq!(pin.turn(tx)?.holds, 0);
            Ok(())
        });
        check_view(&r, &original, Outcome::Pass);
    }
}
