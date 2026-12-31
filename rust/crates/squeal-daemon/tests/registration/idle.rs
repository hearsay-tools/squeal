use super::{
    Driver,
    faults::fixture::{Repo, journal::PASS, wait},
};
use squeal_engine::assembly::{Seed, WorktreeEngine};
use squeal_watch::{RECONCILE, Watch, WatchSpec};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

/// What the engine asks before it leaves out a look: not on every system, nor
/// on every disk, does an event tell of each change (032-1220).
fn looks_may_wait(root: &Path) -> bool {
    let mut watch = Watch::start(root, WatchSpec::default(), 0).unwrap();
    watch.drain(0).unwrap();
    watch.drain(RECONCILE).unwrap();
    watch.may_wait()
}

#[test]
#[ignore = "requires paired Node executables"]
fn watch_reconciliation_preserves_host_idle_but_an_edit_restarts_it() {
    for (minutes, bound) in [("1", 60), ("null", 120)] {
        let repo = Repo::live(PASS, false);
        let config = repo.root.join("squeal.config.json");
        let text = fs::read_to_string(&config).unwrap().replacen(
            '{',
            &format!(r#"{{"runner":{{"hostIdleMinutes":{minutes}}},"#),
            1,
        );
        fs::write(config, text).unwrap();
        let may_wait = looks_may_wait(&repo.root);
        let reg = repo.registration(&repo.root, "watch-idle");
        let mut engine = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        let mut driver = Driver::default();
        let origin = Instant::now();
        // Advance the actual watch and the owner clock together. Edit a tracked
        // non-test file so no active run can mask a missed revision reset.
        for seconds in (0..=30 + bound).step_by(30) {
            if seconds == 30 {
                fs::write(repo.root.join("tracked"), "edited").unwrap();
            }
            let now = origin + Duration::from_secs(seconds);
            let mut scanned = false;
            wait(|| {
                engine.step(seconds * 1000, seconds as i64 * 1000).unwrap();
                if let Some((token, _)) = engine.pending() {
                    scanned = true;
                    driver.idle(&mut engine, Duration::from_secs(120), now);
                    assert!(!engine.control().quiet);
                    engine.ack(token).unwrap();
                }
                driver.idle(&mut engine, Duration::from_secs(120), now);
                engine.control().ready
            });
            // Each look that finds nothing doubles the time to the next one.
            let waits = may_wait && matches!(seconds, 90 | 150);
            assert_eq!(scanned, !waits, "{seconds}");
            let c = engine.control();
            assert_eq!(c.revision, i64::from(seconds >= 30));
            assert_eq!(c.quiet, seconds == 30 + bound, "{seconds}s: {c:?}");
            assert_eq!(c.hosts, usize::from(!c.quiet));
        }
        engine.shutdown().unwrap();
    }
}
