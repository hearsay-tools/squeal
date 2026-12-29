//! 032-1110 B1. The old run can answer a named wait while the edit's own
//! test is blocked. Do not put that answer aside to replay the edit.
use super::*;

fn gate(t: &Scratch) {
    fs::write(t.0.join("edit-gate"), "").unwrap();
    t.write(
        LEAF,
        r#"import {it,expect} from 'vitest';
import {existsSync} from 'node:fs';
import n from './leaf.mjs';
it('leaf',{timeout:30000},async()=>{
 if(n===2)while(existsSync('../edit-gate'))await new Promise(r=>setTimeout(r,10));
 expect(n).toBe(1);
});"#,
    );
}

fn ask(e: &mut WorktreeEngine) {
    let other = file(e, OTHER);
    assert!(!other.current);
    e.request(&[other.file], now() + 30_000).unwrap();
}

fn answer(t: &Scratch, mut e: WorktreeEngine) {
    release(t);
    until(|| {
        pump(&mut e, now());
        assert!(!e.partial_inventory(), "a named wait was set aside");
        file(&e, OTHER).current
    });
    fs::remove_file(t.0.join("edit-gate")).unwrap();
    finish(t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn named_while_the_cut_is_ending() {
    let t = Scratch::new("late-wait");
    let mut e = held(&t, gate);
    ask(&mut e);
    answer(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn named_and_queued_before_the_edit() {
    let t = Scratch::new("late-queued");
    let mut reg = wrapped(&t);
    reg.long_listing = 0;
    let mut e = busy(&t, reg);
    gate(&t);
    busy::ready(&mut e);
    let files = e.status().files.into_iter().map(|f| f.file);
    let own: Vec<_> = files.filter(|f| f.path != OTHER).collect();
    e.request_backlog(&own).unwrap();
    until(|| {
        pump(&mut e, now());
        t.0.join("entered").exists()
    });
    listed_beside(&t, &mut e);
    ask(&mut e);
    assert_eq!(file(&e, OTHER).phase, Some(squeal_scheduler::Phase::Queued));
    edit(&t, &mut e, "leaf.mjs", "export default 2;");
    assert_eq!(lists(&mut e, |e| e.control().ready), 1);
    assert!(e.control().executing && !e.partial_inventory());
    answer(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn forced_run_joins_the_cut_without_queueing() {
    let t = Scratch::new("late-joined");
    let mut e = held(&t, gate);
    let other = file(&e, OTHER);
    assert!(matches!(
        other.phase,
        Some(squeal_scheduler::Phase::Running(_))
    ));
    e.request_live_forced(&[other.file]).unwrap();
    answer(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn waiting_for_the_cut_result_without_a_promotion() {
    let t = Scratch::new("late-holding");
    let mut e = held(&t, gate);
    let other = file(&e, OTHER);
    e.await_files(&[(other.file, other.key)]);
    answer(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn again_before_the_edit_joins_the_running_file() {
    let t = Scratch::new("late-again-before");
    let mut reg = wrapped(&t);
    reg.long_listing = 0;
    let mut e = busy(&t, reg);
    gate(&t);
    busy::backlog(&t, &mut e);
    listed_beside(&t, &mut e);
    let other = file(&e, OTHER);
    assert!(matches!(
        other.phase,
        Some(squeal_scheduler::Phase::Running(_))
    ));
    e.request_again(&[other.file], false).unwrap();
    edit(&t, &mut e, "leaf.mjs", "export default 2;");
    assert_eq!(lists(&mut e, |e| e.control().ready), 1);
    assert!(e.control().executing && !e.partial_inventory());
    answer(&t, e);
}
