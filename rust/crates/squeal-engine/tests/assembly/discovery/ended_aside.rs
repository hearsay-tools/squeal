//! A run that no edit cut ends while the edit's listing goes on, and the next
//! edit ends that listing. The run still waits for a whole listing. Under edits
//! that come faster than one, no edit's own test ran until they stopped.
use super::busy::{now, ready};
use super::cut_aside::{Seen, did, start_files};
use super::*;
use squeal_scheduler::Kind;

/// `slow` runs alone, and nothing cuts it. It ends after an edit has begun a
/// listing, and that listing has not ended when this returns.
fn ended(name: &str) -> (Scratch, WorktreeEngine, Seen) {
    let (t, mut e) = start_files(name);
    t.write("slow-input.mjs", "export default 1;");
    let slow = fs::read_to_string(t.0.join("repo/slow.test.mjs")).unwrap();
    let slow = slow.replace("async()=>{", "async()=>{appendFileSync('../did-slow','x');");
    let head = "import './slow-input.mjs';import {appendFileSync} from 'node:fs';\n";
    t.write("slow.test.mjs", &format!("{head}{slow}"));
    ready(&mut e);
    let files = e.status().files.into_iter().map(|f| f.file);
    let slow: Vec<_> = files.filter(|f| f.path == "slow.test.mjs").collect();
    e.request(&slow, now() + 60_000).unwrap();
    let mut seen = Seen::new();
    seen.until(&mut e, |_, _| t.0.join("entered").exists());
    assert_eq!(e.active_tier().unwrap().kind, Kind::Batch);
    seen.change(&t, &mut e, "leaf.mjs", "export default 2;");
    assert!(seen.parts.is_empty(), "{:?}", seen.parts);
    fs::remove_file(t.0.join("gate")).unwrap();
    // Nobody steps the engine, so it hears of the end and the edit together.
    std::thread::sleep(Duration::from_millis(1_500));
    (t, e, seen)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_has_its_own_part_beside_a_run_that_ended_before_it() {
    let (t, mut e, mut seen) = ended("ended-part");
    seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
    assert!(
        seen.parts.is_empty(),
        "the listing had ended: {:?}",
        seen.parts
    );
    seen.until(&mut e, |seen, _| !seen.parts.is_empty());
    assert_eq!(
        seen.parts,
        [true],
        "the edit's own test waits for all others"
    );
    seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
    let wholes = |name: &str| seen.of(name).map(|(wholes, _)| wholes).collect::<Vec<_>>();
    // The edit's own result comes before the whole list, and the run's after.
    assert_eq!(wholes("leaf")[0], 0);
    assert_eq!(wholes("slow"), [1]);
    e.shutdown().unwrap();
}

/// The run read `slow-input.mjs`, and the edit changes it: its result is old.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_that_reaches_the_ended_run_bars_its_result() {
    let (t, mut e, mut seen) = ended("ended-barred");
    t.write("slow-input.mjs", "export default 2;");
    seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
    seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
    assert_eq!(did(&t, "slow"), 2, "the saved result is of a second run");
    assert_eq!(seen.runs("slow"), 1);
    e.shutdown().unwrap();
}
