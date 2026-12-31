use super::*;
use crate::waiter_lock;
use squeal_policy::{LoadedPolicy, load_policy};
use std::ops::ControlFlow;

struct Poll {
    stamp: consumers::TurnStamp,
    policy: LoadedPolicy,
    hook: Hook,
    news_by: Instant,
}

impl Poll {
    fn new(s: &Session<'_>) -> Self {
        Self {
            stamp: s.read(|tx, c| c.turn_stamp(tx)),
            policy: load_policy(&s.f.settings.root),
            hook: s.hook(s.wait()),
            news_by: Instant::now() + Duration::from_secs(49),
        }
    }

    fn select(&self, f: &Fixture) -> Result<ControlFlow<(), Duration>, Refusal> {
        self.stamp.select_history_idle(
            &f.service.scratch,
            &f.settings.root,
            &self.policy,
            &self.hook,
            self.news_by,
        )
    }

    fn quiet(&self, f: &Fixture) {
        assert_eq!(self.select(f), Ok(Continue(Duration::from_millis(250))));
    }

    fn observe(&self, f: &Fixture) {
        assert_eq!(self.select(f), Ok(Break(())));
    }

    fn wake(&self, f: &Fixture, expected: &str) {
        self.observe(f);
        peer(f, &self.hook, Some(&self.stamp), |ctx| {
            let Break(Reply::Answer {
                report: Some(_),
                answer: Answer::Wake(text),
                ..
            }) = ctx.history_idle(&self.hook, self.news_by, || true)?
            else {
                panic!("expected a wake")
            };
            assert!(text.as_str().unwrap().contains(expected), "{text:?}");
            Ok(())
        })
        .unwrap();
    }
}

#[test]
fn quiet_does_not_need_lifetime_or_release_waiter() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let p = Poll::new(&s);
    let key = p.stamp.consumer().key();
    let scratch = &f.service.scratch;
    let lock = waiter_lock::acquire(scratch, key).unwrap().unwrap();
    let before = s.contact();
    p.quiet(&f);
    sql(
        &f,
        "UPDATE main.test_file_keys SET pending=NULL; UPDATE main.known_states SET validity='pending'",
    );
    p.quiet(&f);
    sql(&f, "UPDATE main.known_states SET validity='stale'");
    p.observe(&f); // Settled, even without news.
    assert_eq!(before, s.contact());
    assert!(waiter_lock::acquire(scratch, key).unwrap().is_none());
    lock.release(false).unwrap();
    waiter_lock::remove(scratch, key).unwrap();
}

#[test]
fn rekey_requests_immediate_trim_but_only_the_guarded_read_can_trim() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let p = Poll::new(&s);
    let scope = s.idle();
    let contact = s.contact();
    p.quiet(&f);
    sql(&f, "UPDATE main.test_file_keys SET key='L'");
    p.observe(&f);
    assert_eq!(s.idle(), scope);
    peer(&f, &p.hook, Some(&p.stamp), |ctx| {
        assert!(matches!(
            ctx.history_idle(&p.hook, p.news_by, || true)?,
            Continue(_)
        ));
        Ok(())
    })
    .unwrap();
    assert!(s.idle().unwrap().owed.is_empty());
    sql(&f, "UPDATE main.test_file_keys SET key='K'");
    sql(&f, RED);
    p.quiet(&f);
    peer(&f, &p.hook, Some(&p.stamp), |ctx| {
        assert!(matches!(
            ctx.history_idle(&p.hook, p.news_by, || panic!())?,
            Continue(_)
        ));
        Ok(())
    })
    .unwrap();
    assert_eq!(s.contact(), contact);
}

#[test]
fn history_is_not_a_heartbeat_or_a_cache_of_the_last_hint() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let p = Poll::new(&s);
    sql(&f, RED);
    p.observe(&f);
    sql(
        &f,
        "UPDATE main.known_states SET outcome='pass',fingerprint=NULL",
    );
    peer(&f, &p.hook, Some(&p.stamp), |ctx| {
        assert!(matches!(
            ctx.history_idle(&p.hook, p.news_by, || panic!())?,
            Continue(_)
        ));
        Ok(())
    })
    .unwrap();
    p.quiet(&f);
    sql(
        &f,
        "UPDATE main.known_states SET outcome='unknown',validity='unknown'",
    );
    p.wake(&f, "UNKNOWN");
}

#[test]
fn new_unlisted_stale_failure_only_through_the_saved_revision() {
    let f = Fixture::new();
    let s = seed(
        &f,
        Harness::ClaudeCode,
        Some(Idle {
            new_test_files: true,
            revision: Some(1),
            ..Default::default()
        }),
    );
    let p = Poll::new(&s);
    sql(&f, RED); // Regression, not a birth.
    sql(&f, "INSERT INTO revisions VALUES('@wt',2,2,NULL,0,'watch','[]');
        INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES (2,'test','app','y','inside',0,2);
        INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,observed_at,fingerprint) VALUES ('@wt',2,'fail','stale',2,'Y')");
    p.quiet(&f);
    sql(
        &f,
        "UPDATE main.known_states SET observed_at=1 WHERE check_id=2",
    );
    p.wake(&f, "inside");
}

#[test]
fn saved_null_waits_for_present_null_not_missing_or_other_project() {
    let f = Fixture::new();
    let mut idle = at_k();
    idle.owed.insert(X.into(), Saved::Key(None));
    let s = seed(&f, Harness::ClaudeCode, Some(idle));
    let p = Poll::new(&s);
    sql(&f, "UPDATE main.test_file_keys SET key=NULL");
    p.quiet(&f);
    sql(&f, "UPDATE main.test_file_keys SET project='other'");
    p.observe(&f); // Trim hint, not a match by path.
    sql(&f, "UPDATE main.test_file_keys SET project='app'");
    sql(&f, RED);
    p.wake(&f, "PASS -> FAIL");
}

#[test]
fn empty_scope_skips_inventory_but_a_scoped_read_never_plans_a_prefix() {
    for (idle, empty) in [
        (None, true),
        (
            Some(Idle {
                revision: Some(1),
                ..Default::default()
            }),
            true,
        ),
        (Some(at_k()), false),
    ] {
        let f = Fixture::new();
        let s = seed(&f, Harness::ClaudeCode, idle);
        let p = Poll::new(&s);
        sql(&f, RED);
        sql(&f, "DELETE FROM checks WHERE id=1");
        if empty {
            p.quiet(&f);
        } else {
            assert_eq!(p.select(&f), Err(Refusal::Unavailable));
        }
    }
}

#[test]
fn timeout_needs_real_seen_and_cannot_reopen_the_news_window() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let mut p = Poll::new(&s);
    sql(&f, RED);
    let contact = s.contact();
    p.news_by = Instant::now();
    p.observe(&f);
    assert_eq!(s.contact(), contact);
    peer(&f, &p.hook, Some(&p.stamp), |ctx| {
        assert!(matches!(
            ctx.history_idle(&p.hook, p.news_by, || true)?,
            Break(Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            })
        ));
        Ok(())
    })
    .unwrap();
    assert!(s.contact().0 > contact.0);
    p.news_by -= Duration::from_secs(3);
    assert_eq!(p.select(&f), Err(Refusal::Unavailable));
    p.news_by = end();
    p.hook = s.hook(s.action(Event::Wait { timeout_ms: 10_000 }, 12_001));
    assert_eq!(p.select(&f), Err(Refusal::Unavailable));
}

#[test]
fn prompt_policy_and_generation_movement_cannot_rebind() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let p = Poll::new(&s);
    sql(&f, RED);
    p.observe(&f);
    peer(&f, &p.hook, Some(&p.stamp), |ctx| {
        assert_eq!(
            hooks::drive::immediate(ctx, settlement::Action::Prompt, |_| Ok(true))?,
            hooks::drive::Applied::Done
        );
        Ok(())
    })
    .unwrap();
    assert_eq!(p.select(&f), Err(Refusal::Conflict));
    assert_eq!(
        peer(&f, &p.hook, Some(&p.stamp), |_| panic!()),
        Err(Refusal::Conflict)
    );
    let active = Poll::new(&s);
    active.quiet(&f);
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"coverage":{"enabled":false}}"#,
    )
    .unwrap();
    assert_eq!(active.select(&f), Err(Refusal::Conflict));
    let old = Poll::new(&s);
    let _ = open(&f.service, &f.settings);
    assert_eq!(old.select(&f), Err(Refusal::Conflict));
}

#[test]
fn engine_arrival_after_hint_excludes_the_historical_call() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let p = Poll::new(&s);
    sql(&f, RED);
    p.observe(&f);
    f.register();
    assert_eq!(
        peer(&f, &p.hook, Some(&p.stamp), |_| panic!(
            "admitted history after arrival"
        )),
        Err(Refusal::Conflict)
    );
    assert!(s.idle().is_some());
}

#[test]
fn legacy_keyless_scope_can_still_wake_an_unlisted_failure() {
    let f = Fixture::new();
    let mut idle = at_k();
    idle.owed.insert(X.into(), Saved::Legacy);
    let s = seed(&f, Harness::ClaudeCode, Some(idle));
    sql(&f, "DELETE FROM main.test_file_keys");
    sql(&f, RED);
    Poll::new(&s).wake(&f, "PASS -> FAIL");
}

#[path = "suspended.rs"]
mod suspended;
