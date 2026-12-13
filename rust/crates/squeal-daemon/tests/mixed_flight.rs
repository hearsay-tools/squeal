use squeal_daemon::{self as daemon, hook_view::Owner};
#[path = "registration/fixture.rs"]
#[allow(dead_code)]
mod fixture;
use daemon::{
    consumers::{self, Pin},
    context::Presence,
    hook_view::Cut,
    stop_facts,
    writer::{Completion, Job, Priority},
};
use fixture::*;
use squeal_engine::outcomes::Outcome;
use squeal_hooks::{Harness, Origin, header::Rest, news::TempRoots};
use squeal_presence::DaemonView;
use squeal_scheduler::Phase;
use squeal_store::repos::TestFileRef;
use std::{
    fs,
    time::{Duration, Instant},
};

fn write<T: Send + 'static>(
    repo: &Repo,
    f: impl Fn(&rusqlite::Transaction<'_>, &str) -> rusqlite::Result<T> + Send + 'static,
) -> T {
    let id = squeal_keys::files::worktree_id(repo.root.to_str().unwrap());
    let mut ticket = repo
        .writer
        .submit(Job::new(id.clone(), Priority::Edit, move |tx| f(tx, &id)))
        .unwrap();
    let mut value = None;
    wait(|| match ticket.poll() {
        None => false,
        Some(Completion::Committed(v)) => {
            value = Some(v);
            true
        }
        Some(Completion::RolledBack { error, .. } | Completion::Ambiguous(error)) => {
            panic!("{error}")
        }
    });
    value.unwrap()
}

fn consumer(repo: &Repo) -> Pin {
    write(repo, |tx, id| {
        Ok(consumers::open(
            tx,
            &consumers::Key::new(id, "s", "main")?,
            &Origin::Start { source: None },
            &consumers::Facts::new(100, Harness::ClaudeCode),
        )?
        .consumer)
    })
}
fn live() -> Presence {
    let header = DaemonView::Alive {
        last_heartbeat_at: 150,
        stopping: None,
        short: None,
        late: None,
    };
    Presence {
        news: header.clone(),
        header,
        edit_down: None,
        rest: Rest::None,
        started: Some(50),
        version: Some(daemon::VERSION.into()),
        scanned: true,
    }
}

fn project(owner: &Owner<'_>, pin: &Pin, cut: &Cut<'_>) -> daemon::hook_view::Guard {
    let roots = TempRoots::new(&[owner.environment().temp().to_str().unwrap()]);
    let (_, guard, _) = cut
        .project_with_external(
            pin,
            200,
            None,
            live(),
            |ext| {
                let sides = daemon::hook_registration::sides(ext.policy()).unwrap();
                stop_facts::Policy::read(owner.environment(), ext, &sides)
                    .map_err(std::io::Error::other)
            },
            |tx, i, policy| {
                let facts = stop_facts::read(
                    tx,
                    &policy,
                    stop_facts::Inputs {
                        pin,
                        turn: 1,
                        harness: Harness::ClaudeCode,
                        endpoint: true,
                        external: i.external,
                        status: &i.status,
                        tests: &i.read,
                        roots: &roots,
                        engine: Some(i.evidence),
                    },
                )?;
                assert!(facts.fresh && facts.fast.current_failure && facts.fast.lane_pending);
                assert_eq!(facts.required().open_tests, ["suite"]);
                assert!(facts.pending_before("suite").0);
                assert!(i.fresh.files[1].current.is_empty());
                assert_eq!(i.status.known.len(), 1);
                Ok(())
            },
        )
        .unwrap();
    guard.recheck(owner).unwrap();
    guard
}

fn mixed() -> Repo {
    let repo = Repo::live(BLOCK, false);
    let config = repo.root.join("squeal.config.json");
    let policy = fs::read_to_string(&config).unwrap().replacen(
        '{',
        r#"{"checks":[{"name":"suite","runner":"nodeTest","tests":["**/x.test.mjs"],"at":"stop"}],"#,
        1,
    );
    fs::write(config, policy).unwrap();
    fs::write(
        repo.root.join("red.test.mjs"),
        "import test from 'node:test';test('red',()=>{throw Error('fail')});",
    )
    .unwrap();
    repo
}

fn start(repo: &Repo) -> daemon::registration::Handle {
    let (pool, _) = single_slot(repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    run(&h);
    h
}

fn owner<'a>(repo: &'a Repo, h: &'a daemon::registration::Handle) -> Owner<'a> {
    Owner::bind(&repo.scratch, h, &settings(&repo.root), h.incarnation()).unwrap()
}

fn run(h: &daemon::registration::Handle) {
    assert_eq!(h.evidence(end()).unwrap().files.len(), 2);
    h.request(vec![TestFileRef::new("app", "red.test.mjs")], 5000, end())
        .unwrap();
    wait(|| h.hook_status(end()).unwrap().files[0].phase == Some(Phase::Settled));
    assert_eq!(h.request_groups(&["suite"], end()).unwrap(), 1);
    wait(|| h.temp().join("starts").exists());
}

#[test]
#[ignore = "requires paired Node executables"]
fn fresh_failure_and_open_group_while_node_is_gated() {
    let repo = mixed();
    let h = start(&repo);
    let owner = owner(&repo, &h);
    let pending = owner.inspect(end()).unwrap();
    assert!(pending.ready && !pending.refining && !pending.fresh);
    assert!(!pending.files[0].current);
    let pin = consumer(&repo);
    assert!(!h.confirm(&pending, end()).unwrap());
    assert_eq!(h.request_groups(&["suite"], end()).unwrap(), 1);
    let submitted = repo.writer.stats().submitted;
    let cut = owner
        .fresh(Instant::now() + Duration::from_secs(2))
        .unwrap();
    let e = cut.evidence();
    assert!(e.fresh && e.ready && !e.quiet && !e.refining);
    let red = &e.files[0];
    assert!(
        red.current
            && red
                .known
                .as_ref()
                .unwrap()
                .checks
                .iter()
                .any(|c| c.outcome == Outcome::Fail)
    );
    let flight = &e.files[1];
    assert!(flight.required && flight.keyed && !flight.current);
    assert!(matches!(flight.phase, Some(Phase::Running(_))));
    let guard = project(&owner, &pin, &cut);
    assert!(repo.read(|tx| guard.revalidate(tx)));
    assert_eq!(repo.writer.stats().submitted, submitted);
    assert!(h.confirm(e, end()).unwrap());
    assert!(h.last().unwrap().executing);
    fs::write(h.temp().join("go"), "").unwrap();
    wait(|| !h.last().unwrap().running);
    assert_eq!(fs::read(h.temp().join("starts")).unwrap(), b"x");
    assert!(!h.confirm(e, end()).unwrap());
    assert!(guard.recheck(&owner).is_err());
    assert!(!repo.read(|tx| guard.revalidate(tx)));
    let complete = owner.fresh(end()).unwrap();
    assert!(complete.evidence().files.iter().all(|f| f.current));
    h.retire(end()).unwrap();
}

#[path = "mixed_flight/races.rs"]
mod races;
