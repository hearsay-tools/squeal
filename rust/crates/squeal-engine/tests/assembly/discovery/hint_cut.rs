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

pub(super) fn branch(t: &Scratch) {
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

// FSEvents delivers asynchronously. Step at a frozen watch clock until the
// fixture's only write starts a debounce. Confirmation, not a watch step,
// must then drain that hint. A full look without a hint cannot cut early.
fn wait_for_hint(e: &mut WorktreeEngine) {
    let before = e.kit_watch_due();
    let frozen = now();
    until(|| {
        e.step(frozen, 1_000 + frozen as i64).unwrap();
        assert!(e.pending().is_none());
        e.kit_watch_due() < before
    });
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
        wait_for_hint(&mut e);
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

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn unchanged_rewrite_keeps_the_cut_for_an_edit() {
    noisy("same", "writeFileSync('shared.mjs','export default 1;');");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn unchanged_touch_keeps_the_cut_for_an_edit() {
    noisy("touch", "const d=new Date();utimesSync('shared.mjs',d,d);");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn unchanged_restore_keeps_the_cut_for_an_edit() {
    noisy(
        "restore",
        "writeFileSync('shared.mjs','export default 2;');writeFileSync('shared.mjs','export default 1;');",
    );
}

/// The background writer changes a direct import of another test. Its final
/// bytes are already back before the owner can drain the hint. Only the edit
/// of the unrelated leaf should cut the blocked group.
fn noisy(kind: &str, action: &str) {
    let t = Scratch::new(&format!("hint-{kind}"));
    let mut e = busy(&t, t.reg());
    t.write("shared.mjs", PASS);
    t.write("other.test.mjs", "import {it,expect} from 'vitest';import n from './shared.mjs';it('other',()=>expect(n).toBe(1));");
    t.write(
        "slow.test.mjs",
        &format!(
            r#"import {{it}} from 'vitest';
import {{existsSync,utimesSync,writeFileSync}} from 'node:fs';
it('slow',{{timeout:60000}},async()=>{{if(existsSync('../entered'))return;
writeFileSync('../entered','');while(!existsSync('../go')) await new Promise(r=>setTimeout(r,10));
{action}writeFileSync('../wrote','');
while(existsSync('../gate')) await new Promise(r=>setTimeout(r,10));}});"#
        ),
    );
    let run = backlog(&t, &mut e);
    let rev = e.control().revision;
    fs::write(t.0.join("go"), "").unwrap();
    until(|| t.0.join("wrote").exists());
    wait_for_hint(&mut e);
    e.confirm_inputs(1_000 + now() as i64).unwrap();
    // Give a spurious cancellation time to reach the blocked worker.
    let start = Instant::now();
    until(|| {
        assert!(pump(&mut e, now()).is_none(), "false hint cut: {kind}");
        start.elapsed() >= Duration::from_secs(2)
    });
    assert_eq!(e.active_tier().map(|t| t.id), Some(run));
    assert_eq!(e.control().revision, rev);
    t.write("leaf.mjs", FAIL);
    let cut = super::busy::outcome(&mut e);
    assert_eq!(cut.end, End::Cancelled);
    let next = super::busy::outcome(&mut e);
    let leaf = next
        .files
        .iter()
        .find(|f| f.file.path == "leaf.test.mjs")
        .unwrap();
    assert_eq!(leaf.decision, Decision::Accepted);
    assert_eq!(leaf.states[0].outcome, Outcome::Fail);
    e.shutdown().unwrap();
}
