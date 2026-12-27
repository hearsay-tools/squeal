//! Draft only: source-inspected, NOT compiled or run.
//! Integrate as a sibling of boundary/live.rs's growth and settling modules.
//! Both base 9c9420a and head c63ae7f must run this identical source.
//! Add #[path = "held_growth.rs"] mod held_growth; to boundary/live.rs
//! only after agreeing integration. No production seam is needed.
use super::settling::tree::*;
use super::*;
use std::sync::mpsc;

const A: &str = "a.test.mjs";
const BOUND: Duration = Duration::from_secs(30);

fn worktree(t: &Tree) -> String {
    squeal_store::layout::worktree_id_of_real_path(t.root.to_str().unwrap())
}

// Set the Stop policy before registering the second engine. The incomplete
// suite makes Stop count a hold without needing an untold failure. The first
// engine is the existing growth fixture, with its ordinary at-edit policy.
fn second_at_stop(f: &Fixture, first: &Tree) -> Tree {
    let root = first.root.parent().unwrap().join("peer");
    repo::git(&first.root, &["worktree", "add", "-q", "--detach", "../peer"]);
    files(&root, &["app"]);
    let config = root.join("squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    let text = text.replace(r#""at":"edit""#, r#""at":"stop""#);
    let text = text.replacen(
        '{',
        r#"{"stop":{"requireFullSuite":true,"maxHolds":8},"#,
        1,
    );
    fs::write(config, text).unwrap();
    let mut settings = f.settings.clone();
    settings.root = root.clone();
    let home = root.parent().unwrap().join("peer-lane");
    lane(&mut settings, home.clone(), peer_config());
    let reply = f.service.register(settings, None, end()).unwrap();
    let t = Tree {
        root,
        home,
        id: reply["registration"].as_str().unwrap().into(),
        session: "peer".into(),
    };
    t.introduce(f);
    t.silent(f); // Warm the already-registered consumer's quiet projection.
    t
}

type Views = Vec<(i64, String, Option<String>, i64)>;
type Marks = Vec<(String, String)>;

// Only reads: do not introduce a Job::new/Unknown write that would flush the
// head's cached image and erase the very distinction under investigation.
fn delivery_state(f: &Fixture, t: &Tree) -> (i64, bool, u64, Views, Marks) {
    let id = worktree(t);
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        let c = Key::new(&id, &t.session, "main")?.resolve(tx)?.unwrap();
        let turn = c.turn(tx)?;
        let views = tx.prepare(
            "SELECT check_id,outcome,fingerprint,told_at FROM consumer_views
             WHERE worktree_id=? AND session_id=? AND agent_id='main'
             ORDER BY check_id",
        )?.query_map([&id, &t.session], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?.collect::<rusqlite::Result<Views>>()?;
        // The global mark rows encode implicit pass delivery. Neither engine
        // runs another hook during the held interval, so all must stay equal.
        let marks = tx.prepare(
            "SELECT key,value FROM meta WHERE key GLOB 'view-mark:*' ORDER BY key",
        )?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Marks>>()?;
        Ok((turn.holds, turn.idle.is_some(), c.turn_stamp(tx)?.stamp(None).turn, views, marks))
    }).unwrap()
}

fn key(f: &Fixture, t: &Tree, name: &str) -> Option<String> {
    let id = worktree(t);
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        tx.query_row(
            "SELECT key FROM test_file_keys WHERE worktree_id=? AND project='app' AND path=?",
            [id.as_str(), name], |r| r.get(0),
        )
    }).unwrap()
}

#[test]
#[ignore = "requires paired Node executables"]
fn late_result_growth_refuses_a_stop_without_counting_or_spending_news() {
    let (f, first) = start(peer_config());
    let t = second_at_stop(&f, &first);
    assert!(key(&f, &t, A).is_some());
    let before = delivery_state(&f, &t);
    assert_eq!(before.0, 0);
    let held = t.held("testFiles");
    t.hold("testFiles");

    let reply = thread::scope(|scope| {
        let (entered, reached) = mpsc::channel();
        let (resume, resumed) = mpsc::channel();
        let (f, t) = (&f, &t);
        let hook = scope.spawn(move || {
            crate::hook_read::BEFORE_HOLD.set(Some(Box::new(move || {
                entered.send(()).unwrap();
                resumed.recv_timeout(BOUND).expect("release held Stop");
            })));
            let mut hook = event(Harness::ClaudeCode, "main", None,
                Event::Stop { active: false, guarded: false });
            hook.session = t.session.as_str().into();
            let Action::Prepare(p) = &mut hook.action else { unreachable!() };
            p.started_ms -= 550; // Expire record grace without a sleep.
            let value = f.service.dispatch(Request::Hook {
                registration: t.id.clone(), root: t.root.clone(), hook,
            }, Instant::now() + BOUND);
            assert!(crate::hook_read::BEFORE_HOLD.take().is_none(),
                "Stop must reach the no-prepared-news CountHold seam");
            value.map(|v| Reply::decode(&v).unwrap())
        });
        reached.recv_timeout(BOUND).expect("Stop reached BEFORE_HOLD");
        assert_eq!(delivery_state(f, t), before);

        // Real runner result-save, not an inventory or arbitrary SQL writer.
        super::growth::reads(f, &first, A, r#"{"paths":["tracked"]}"#);
        wait(|| t.held("testFiles") > held);
        assert_eq!(key(f, t, A), None, "peer key withdrawn before resuming");
        assert_eq!(delivery_state(f, t), before);
        // Runner-only fixture input; replacement becomes new failure news.
        fs::write(t.home.join("fails"), A).unwrap();
        resume.send(()).unwrap();
        hook.join().unwrap()
    });

    assert!(matches!(reply, Err(Refusal::Conflict)), "{:?}", reply.err());
    eprintln!("forced-order: late guard refused Conflict, holds/turn/views unchanged");
    assert_eq!(delivery_state(&f, &t), before);
    assert_eq!(key(&f, &t, A), None);
    t.release("testFiles");
    // The peer can inherit the first tree's identical passing result. Force
    // the scripted replacement so this checks subsequent delivery, not reuse.
    wait(|| {
        let v = t.status(&f);
        v["observation"]["ready"].as_bool() == Some(true)
            && v["observation"]["running"].as_bool() == Some(false)
            && looked_again(&v)
    });
    t.force(&f, A);
    t.settled(&f, A, "fail");
    told(t.batch(&f), FAILED, A);
    t.silent(&f);
    t.silent(&f);
    assert_eq!(delivery_state(&f, &t).0, before.0);
}

