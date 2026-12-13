use super::policy::{block, delayed};
use super::*;

impl Case {
    pub(super) fn history(&self, active: bool, stopped: bool) -> Reply {
        let value = self
            .f
            .service
            .event(
                &self.f.settings.root,
                &self.id,
                &delayed(active),
                end(),
                |ctx, h| hooks::drive::Step::take(ctx, h)?.fast_fixture(ctx, Some(stopped), None),
            )
            .unwrap();
        Reply::decode(&value).unwrap()
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn requested_stop_excuses_open_work_but_outage_keeps_the_group_remedy() {
    let config = format!(r#"{REQUIRED},"stop":{{"requireFullSuite":true}}"#);
    let c = Case::new(Harness::ClaudeCode, &config, RED);
    c.open("main");
    let (text, id) = block(c.history(false, true));
    let text = text.split_once("\n\n").unwrap().0;
    assert!(
        text.contains("sq start")
            && text.contains("sq run --all")
            && !text.contains("sq run suite --wait"),
        "{text}"
    );
    if let Some(id) = id {
        c.vote("main", id, true)
    }
    assert_eq!(c.turn("main").unwrap().0.holds, 0);
    let (text, id) = block(c.history(false, false));
    let text = text.split_once("\n\n").unwrap().0;
    assert!(
        !text.contains("sq start") && text.contains("sq run suite --wait"),
        "{text}"
    );
    if let Some(id) = id {
        c.vote("main", id, true)
    }
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn three_confirmed_revision_misses_do_not_install_unchecked_idle() {
    let c = Case::new(Harness::ClaudeCode, REQUIRED, RED);
    c.open("main");
    c.act("main", settlement::Action::Prompt);
    c.act("main", settlement::Action::RecordWait);
    let first = c.handle().evidence(end()).unwrap().revision;
    fn edit(ctx: &hooks::Live<'_>, revision: u64) {
        fs::write(
            ctx.settings.root.join("tracked"),
            format!("{RED}\n// {revision}"),
        )
        .unwrap();
        assert_eq!(
            ctx.handle.evidence(ctx.deadline).unwrap().revision,
            revision as i64 + 1
        );
    }
    let value =
        c.f.service
            .event(
                &c.f.settings.root,
                &c.id,
                &delayed(false),
                end(),
                |ctx, h| hooks::drive::Step::take(ctx, h)?.fast_fixture(ctx, None, Some(edit)),
            )
            .unwrap();
    let (text, id) = block(Reply::decode(&value).unwrap());
    assert!(
        id.is_none() && text.contains("revision changed 3 times"),
        "{text}"
    );
    assert_eq!(c.handle().evidence(end()).unwrap().revision, first + 3);
    assert!(c.turn("main").unwrap().0.idle.is_none());
}

#[test]
#[ignore = "requires paired Node executables"]
fn failure_after_at_stop_seed_stays_owed_not_a_reconstructed_header() {
    let c = Case::start(
        Harness::ClaudeCode,
        r#""baseline":{"onStart":"lookup-then-run-missing"},"stop":{"waitMs":1500}"#,
        r#"import test from 'node:test';
import {existsSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {setTimeout} from 'node:timers/promises';
test('arrived',async()=>{
 const dir=tmpdir();writeFileSync(dir+'/starts','');
 const end=Date.now()+15000;
 while(!existsSync(dir+'/go')){if(Date.now()>end)throw Error('test gate');await setTimeout(10)}
 throw Error('failed');
});"#,
    );
    let h = c.handle();
    wait(|| h.temp().join("starts").exists());
    let reply = c.main(false);
    fs::write(h.temp().join("go"), "").unwrap();
    let Reply::Pending { wait: token, .. } = reply else {
        panic!("{:?}", reply.encode())
    };
    wait(|| h.last().is_ok_and(|o| o.notifications > 0 && !o.running));
    let reply = c.poll(token);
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
    let reply = c.main(false);
    let Reply::Answer {
        answer: Answer::Context(text),
        report: Some(id),
        ..
    } = reply
    else {
        panic!("{:?}", reply.encode())
    };
    assert!(text.as_str().unwrap().contains("arrived"));
    c.vote("main", id, true);
    assert!(matches!(
        c.main(false),
        Reply::Answer {
            answer: Answer::Silent,
            report: None,
            ..
        }
    ));
}
