//! 032-1070: the engine read all installed packages from the disk seven times
//! for one edit. Now once where the edit is taken in, once for the keys and once
//! after the run. Each of the three finds an install that changed before it.
use super::linked_folders::{npm, package, write};
use super::linked_modules::node_test;
use super::*;
use squeal_engine::install::package_readings;

/// Says that it has loaded its packages, and then waits while `gate` is there.
const TEST: &str = "import test from 'node:test';import n from 'dep';import fs from 'node:fs';
import v from './v.mjs';
test('works',async()=>{const [gate,began]=['gate','began'].map(f=>process.cwd()+'/../'+f);
fs.writeFileSync(began,'');while(fs.existsSync(gate))await new Promise(r=>setTimeout(r,5));
if(n!==1||!v)throw Error('wrong')})";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// In the worktree.
    Own,
    /// One package is a link to a folder outside.
    Folder,
    /// `node_modules` itself is one, where the listing does not look.
    Modules,
}
const KINDS: [Kind; 3] = [Kind::Own, Kind::Folder, Kind::Modules];

fn started(name: &str, kind: Kind) -> (Scratch, WorktreeEngine, Instant) {
    let t = node_test(name);
    t.write("a.test.mjs", TEST);
    t.write("v.mjs", "export default 1;");
    install(&t, kind, 1);
    // An edit withdraws only a part of the keys if that is a small one.
    for n in 0..8 {
        let test = format!("import test from 'node:test';test('{n}',()=>{{}});");
        t.write(&format!("b{n}.test.mjs"), &test);
    }
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let clock = Instant::now();
    ends(&mut e, clock, Outcome::Pass);
    (t, e, clock)
}

fn outcome(e: &WorktreeEngine) -> Option<Outcome> {
    let (c, status) = (e.control(), e.status());
    let file = status.files.iter().find(|f| f.file.path == "a.test.mjs")?;
    let known = file.known.as_ref()?;
    (c.ready && !c.running && file.current).then(|| known.states[0].outcome)
}

#[track_caller]
fn ends(e: &mut WorktreeEngine, clock: Instant, wanted: Outcome) {
    until(|| {
        turn(e, clock);
        outcome(e) == Some(wanted)
    });
}

fn install(t: &Scratch, kind: Kind, n: u8) {
    let index = format!("export default {n};");
    if kind == Kind::Folder {
        package(&t.0.join("dep"), "dep", &index);
        if n == 1 {
            npm(&t.0.join("repo"), "dep");
        }
        return;
    }
    let mut modules = t.0.join("repo/node_modules");
    if kind == Kind::Modules {
        let shared = t.0.join("shared/node_modules");
        if n == 1 {
            std::os::unix::fs::symlink(&shared, &modules).unwrap();
        }
        modules = shared;
    }
    package(&modules.join("dep"), "dep", &index);
    let lock = format!(r#"{{"packages":{{"node_modules/dep":{{"version":"{n}.0.0"}}}}}}"#);
    write(&modules.join(".package-lock.json"), &lock);
}

/// As the daemon's journal does: it asks for the keys that an edit withdraws.
fn turn(e: &mut WorktreeEngine, clock: Instant) -> (bool, Option<ResultBatch>) {
    let now = clock.elapsed().as_millis() as u64;
    e.step(now, 1_000 + now as i64).unwrap();
    let Some((token, write)) = e.pending() else {
        return (false, None);
    };
    let batch = match write {
        Write::Results(r) => Some(r.clone()),
        _ => None,
    };
    let edit = matches!(write, Write::Revision(_));
    let some = edit && e.pending_withdrawal().is_some();
    e.ack(token).unwrap();
    (some, batch)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_reads_the_packages_three_times() {
    for kind in KINDS {
        let (t, mut e, clock) = started("readings", kind);
        let before = package_readings();
        t.write("v.mjs", "export default 2;");
        let mut narrow = false;
        until(|| {
            let (some, batch) = turn(&mut e, clock);
            narrow |= some;
            batch.is_some()
        });
        assert!(narrow);
        let read = package_readings() - before;
        assert!(read <= 3, "{read} readings, {kind:?}");
        ends(&mut e, clock, Outcome::Pass);
        e.shutdown().unwrap();
    }
}

/// Between the edit and its keys. The engine has already looked at the disk.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_install_right_after_the_edit_withdraws_all_and_is_in_the_keys() {
    for kind in KINDS {
        let (t, mut e, clock) = started("readings-edit", kind);
        t.write("v.mjs", "export default 2;");
        until(|| {
            let now = clock.elapsed().as_millis() as u64;
            e.step(now, 1_000 + now as i64).unwrap();
            matches!(e.pending(), Some((_, Write::Revision(_))))
        });
        install(&t, kind, 2);
        assert!(e.pending_withdrawal().is_none(), "{kind:?}");
        let (token, _) = e.pending().unwrap();
        e.ack(token).unwrap();
        ends(&mut e, clock, Outcome::Fail);
        e.shutdown().unwrap();
    }
}

/// After the run has loaded its packages. It never becomes a result.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_install_during_the_run_refuses_its_pass() {
    for kind in KINDS {
        let (t, mut e, clock) = started("readings-run", kind);
        let (gate, began) = (t.0.join("gate"), t.0.join("began"));
        fs::write(&gate, "").unwrap();
        fs::remove_file(&began).unwrap();
        t.write("v.mjs", "export default 2;");
        until(|| {
            turn(&mut e, clock);
            began.exists()
        });
        install(&t, kind, 2);
        fs::remove_file(&gate).unwrap();
        until(|| {
            let (_, batch) = turn(&mut e, clock);
            let mut files = batch.iter().flat_map(|b| &b.files);
            let pass = files.any(|f| {
                let failed = f.states.iter().any(|s| s.outcome == Outcome::Fail);
                f.file.path == "a.test.mjs" && f.decision == Decision::Accepted && !failed
            });
            assert!(!pass, "{kind:?}");
            outcome(&e) == Some(Outcome::Fail)
        });
        e.shutdown().unwrap();
    }
}
