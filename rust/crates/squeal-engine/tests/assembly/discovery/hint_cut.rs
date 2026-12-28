//! 032-1110. A hint may stop work before revision ack. It cannot say which
//! inputs a verdict belongs to. Change the tree while the writer is held.
use super::busy::{backlog, busy, now};
use super::*;
use squeal_engine::assembly::CancelCause;

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn watch_cuts_before_revision_ack_and_a_second_save_wins() {
    race(Gap::Cut);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn confirmation_cuts_before_revision_ack_and_a_second_save_wins() {
    race(Gap::Confirm);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_save_between_cut_and_request_wins() {
    race(Gap::Listing);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_save_during_the_new_run_bars_its_pass() {
    race(Gap::Run);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_or_deleted_import_during_the_cut_changes_the_answer() {
    race(Gap::Add);
    race(Gap::Delete);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_branch_switch_during_the_cut_changes_the_answer() {
    race(Gap::Switch);
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Gap {
    Cut,
    Confirm,
    Listing,
    Run,
    Add,
    Delete,
    Switch,
}

const PASS: &str = "export default 1;";
const FAIL: &str = "export default 2;";

fn branch(t: &Scratch) {
    use crate::scratch::git;
    for (name, value) in [("broken", FAIL), ("original", PASS)] {
        git(t, &["switch", "-c", name]);
        t.write("near.js", value);
        git(t, &["add", "near.js"]);
        git(
            t,
            &[
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.com",
                "commit",
                "-qm",
                name,
            ],
        );
    }
}

fn race(gap: Gap) {
    let t = Scratch::new(&format!("hint-{gap:?}"));
    let mut e = busy(&t, t.reg());
    t.write("near.js", PASS);
    if gap == Gap::Delete {
        t.write("near.js", FAIL);
        t.write("near.mjs", PASS);
    }
    if gap == Gap::Switch {
        branch(&t);
    }
    t.write("leaf.mjs", "export {default} from './near';");
    if gap == Gap::Run {
        t.write(
            "leaf.test.mjs",
            r#"import {it,expect} from 'vitest';import n from './leaf.mjs';
import {existsSync,writeFileSync} from 'node:fs';
it('leaf',async()=>{if(existsSync('../hold')){writeFileSync('../inside','');
while(existsSync('../hold')) await new Promise(r=>setTimeout(r,10));} expect(n).toBe(1);});"#,
        );
    }
    let run = backlog(&t, &mut e);
    let rev = e.control().revision;
    t.write(
        "leaf.mjs",
        "export {default} from './near'; // still passes",
    );
    if gap == Gap::Confirm {
        assert!(!e.confirm_inputs(1_000 + now() as i64).unwrap());
    } else {
        until(|| {
            e.step(now(), 1_000 + now() as i64).unwrap();
            if e.pending_pass_changed() {
                return true;
            }
            if let Some((token, _)) = e.pending() {
                e.ack(token).unwrap();
            }
            false
        });
    }
    assert_eq!(e.control().revision, rev);
    // A duplicate cancellation cannot send a second request. Before the fix
    // this call itself sent the first one, because the writer had not acked.
    assert!(
        !e.cancel_tier(run, CancelCause::Backlog).unwrap(),
        "late cut: {gap:?}"
    );
    if gap == Gap::Listing {
        until(|| {
            if let Some((token, write)) = e.pending() {
                if matches!(write, Write::Inventory(_)) {
                    return true;
                }
                e.ack(token).unwrap();
            }
            e.step(now(), 1_000 + now() as i64).unwrap();
            false
        });
    }
    if gap == Gap::Run {
        fs::write(t.0.join("hold"), "").unwrap();
        until(|| {
            pump(&mut e, now());
            t.0.join("inside").exists()
        });
    }
    match gap {
        Gap::Add => t.write("near.mjs", FAIL),
        Gap::Delete => fs::remove_file(t.0.join("repo/near.mjs")).unwrap(),
        Gap::Switch => crate::scratch::git(&t, &["switch", "broken"]),
        _ => t.write("leaf.mjs", FAIL),
    }
    if gap == Gap::Run {
        fs::remove_file(t.0.join("hold")).unwrap();
    }
    until_in(35, || {
        let Some(batch) = pump(&mut e, now()) else {
            return false;
        };
        let Some(leaf) = batch
            .files
            .iter()
            .find(|f| f.file.path == "leaf.test.mjs" && f.decision == Decision::Accepted)
        else {
            return false;
        };
        assert_eq!(leaf.states[0].outcome, Outcome::Fail, "stale pass: {gap:?}");
        true
    });
    e.shutdown().unwrap();
}
