//! Count the current-state verification query in the actual fresh read, not
//! in its later (separate transaction) durable guard.
use super::{Fixture, end, repo, wait};
use crate::{
    self as daemon, consumers,
    context::{Event, Presence, STATUS_QUERIES},
    hook_read::Owner,
    hook_read::{Mode, News, Plan, Request},
    writer::{Completion, Job, Priority},
};
use squeal_hooks::{Harness, header::Rest};
use squeal_presence::DaemonView;
use std::fs;

#[test]
#[ignore = "requires paired Node executables"]
fn edited_fresh_read_checks_current_states_once_including_alongside() {
    let mut f = Fixture::new();
    let root = &f.settings.root;
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let policy = format!(
        r#"{{
        "complexity":{{"enabled":true}},"delivery":{{"uncoveredEdits":true}},
        "baseline":{{"onStart":"lookup-then-run-missing"}},
        "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}}
    }}"#
    );
    fs::write(root.join("squeal.config.json"), policy).unwrap();
    fs::write(
        root.join("x.test.mjs"),
        "import test from 'node:test';test('green',()=>{});",
    )
    .unwrap();
    fs::write(root.join("peer.mjs"), "export default 1;").unwrap();
    repo::git(root, &["add", "."]);
    fs::create_dir(root.join("node_modules")).unwrap();
    f.settings.node = std::env::var_os("SQUEAL_NODE").unwrap().into();
    f.settings.bundle = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    )
    .into();
    let registration = f.register();
    let engine = f
        .service
        .registry
        .lock()
        .unwrap()
        .active(root, &registration, end())
        .unwrap();
    let h = &engine.handle;
    let owner = Owner::bind(&f.service.scratch, h, &f.settings, &registration).unwrap();
    wait(|| {
        h.hook_status(end())
            .unwrap()
            .files
            .first()
            .is_some_and(|f| f.phase == Some(squeal_scheduler::Phase::Settled))
    });
    let id = squeal_keys::files::worktree_id(root.to_str().unwrap());
    let mut ticket = f.service.writers[0]
        .submit(Job::new(id.clone(), Priority::Edit, move |tx| {
            consumers::open_at_stop(
                tx,
                &consumers::Key::new(&id, "s", "main")?,
                &consumers::Facts::new(100, Harness::ClaudeCode),
            )?
            .ok_or(rusqlite::Error::InvalidQuery)
        }))
        .unwrap();
    let mut pin = None;
    wait(|| match ticket.poll() {
        None => false,
        Some(Completion::Committed(p)) => {
            pin = Some(p);
            true
        }
        _ => panic!("consumer setup failed"),
    });
    let req = Request {
        writing: None,
        pin: &pin.unwrap(),
        turn: 1,
        harness: Harness::ClaudeCode,
        endpoint: true,
        process: None,
        command: &"sq".into(),
        at: 200,
        end: end(),
    };
    let header = DaemonView::Alive {
        last_heartbeat_at: 150,
        stopping: None,
        short: None,
        late: None,
    };
    fs::write(root.join("peer.mjs"), "export default 2;").unwrap();
    crate::late::beside_edit(|| {
        let live = Presence {
            news: header.clone(),
            header: header.clone(),
            edit_down: None,
            rest: Rest::None,
            started: Some(50),
            version: Some(daemon::VERSION.into()),
            scanned: true,
        };
        STATUS_QUERIES.set(0);
        daemon::context::DELIVERY_PROJECTIONS.set(0);
        req.observe(
            &f.service.scratch,
            Mode::Fresh(&owner),
            live,
            Plan::News(News {
                event: Event::Tool,
                edited: true,
                at_revision: None,
                handed: None,
            }),
            |step| {
                assert_eq!(daemon::context::DELIVERY_PROJECTIONS.get(), 2);
                assert_eq!(STATUS_QUERIES.get(), 1);
                assert!(std::sync::Arc::ptr_eq(
                    &step.status,
                    &step.delta.as_ref().unwrap().status
                ));
                assert!(
                    step.delta
                        .unwrap()
                        .prepared
                        .text
                        .unwrap()
                        .as_str()
                        .unwrap()
                        .starts_with("SQUEAL · No result for peer.mjs")
                );
                Ok(())
            },
        )
    });
}
