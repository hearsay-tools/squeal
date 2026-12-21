//! Real node:test work under the host's limits from the first turn: a user
//! cap of two host slots under a clone limit of four, both permits held by
//! another process, then released.
use super::*;
use crate::daemon::host_pool::thread::Health;
use crate::engine::wait;
use squeal_presence::host::read_record;

const FILES: [&str; 4] = ["a", "b", "c", "d"];

/// Four gated node:test files with a lookup-then-run-missing baseline: the
/// first planning turn asks for Backlog work.
fn gated(gate: &Path) -> Repo {
    // A plain temporary path: its Debug quoting is a valid JS string.
    let gate = format!("{:?}", gate.to_str().unwrap());
    Repo::init(|root| {
        let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let policy = format!(
            r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},
              "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
              "coverage":{{"enabled":false}}}}"#
        );
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        let test = format!(
            r#"import test from 'node:test';
import {{existsSync,appendFileSync}} from 'node:fs';
import {{setTimeout}} from 'node:timers/promises';
const gate={gate};
test('works',async()=>{{
 appendFileSync(gate+'/starts','x');
 const end=Date.now()+30000;
 while(!existsSync(gate+'/go')){{if(Date.now()>end)throw Error('test gate');await setTimeout(10)}}
}});"#
        );
        for name in FILES {
            fs::write(root.join(format!("{name}.test.mjs")), &test).unwrap();
        }
    })
}

fn starts(gate: &Path) -> usize {
    fs::read(gate.join("starts")).map_or(0, |b| b.len())
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_first_turn_runs_under_host_limits_with_permits_held_elsewhere() {
    let gate = tempfile::tempdir().unwrap();
    let gate = gate.path().canonicalize().unwrap();
    let h = Hosted::new(Store::dev(gated(&gate)), "first", 4);
    h.user_config(r#"{"capacity":{"hostSlots":2}}"#);
    let holder = hp::hold_elsewhere(&h.dir, &[0, 1]);
    let root = h.repo.root.clone();
    let a = h.start(&root).unwrap();
    wait(|| a.last().is_ok_and(|o| o.ready));
    // Both host permits are held elsewhere: nothing starts, nothing local.
    std::thread::sleep(Duration::from_millis(1_500));
    assert_eq!(starts(&gate), 0, "no test ran without a host permit");
    assert_eq!(h.runtime.capacity().usage().local, 0);
    assert_eq!(h.gate.calls(&root), 1);

    holder.finish();
    wait(|| starts(&gate) > 0);
    std::thread::sleep(Duration::from_millis(1_000));
    let running = starts(&gate);
    assert!((1..=2).contains(&running), "{running} files at a cap of 2");
    let held = hp::busy_elsewhere(&h.dir, &[0, 1, 2, 3]);
    assert!(!held.is_empty() && held.iter().all(|i| *i < 2), "{held:?}");
    for i in &held {
        let record = read_record(&h.dir.permit(*i));
        assert_eq!(record["worktreeId"].as_str(), Some(id(&root).as_str()));
        assert_eq!(record["pid"].as_i64(), Some(i64::from(std::process::id())));
    }
    assert!(h.runtime.capacity().usage().local <= 2);

    fs::write(gate.join("go"), "").unwrap();
    wait(|| {
        let detail = a.status(true, end()).unwrap().detail.unwrap();
        detail.files.len() == FILES.len() && detail.files.iter().all(|f| f.current)
    });
    assert_eq!(starts(&gate), FILES.len(), "each file ran once");
    assert!(!retire(&a).failed);
    assert_eq!(h.finish(), Health::Ended);
}
