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
            ctx.engine()
                .unwrap()
                .evidence(ctx.deadline)
                .unwrap()
                .revision,
            revision as i64 + 1
        );
    }
    // Each edit is a round of the real engine.
    let value = still(|| {
        c.f.service.event(
            &c.f.settings.root,
            &c.id,
            &delayed(false),
            end(),
            |ctx, h| hooks::drive::Step::take(ctx, h)?.fast_fixture(ctx, None, Some(edit)),
        )
    })
    .unwrap();
    let (text, id) = block(Reply::decode(&value).unwrap());
    assert!(
        id.is_none() && text.contains("revision changed 3 times"),
        "{text}"
    );
    assert_eq!(c.handle().evidence(end()).unwrap().revision, first + 3);
    assert!(c.turn("main").unwrap().0.idle.is_none());
}

#[path = "first.rs"]
mod first;
