//! 032-1272: until its first listing a start compares the folders whose names
//! the stored keys have. Git does not tell of a name there that it ignores.
use super::*;

/// The next look at the files, before any listing has ended. True: it takes
/// the stored keys back.
#[track_caller]
fn look(e: &mut WorktreeEngine, now: u64) -> bool {
    let mut back = None;
    until(|| {
        e.step(now, 1_000 + now as i64).unwrap();
        if let Some((token, write)) = e.pending() {
            assert!(matches!(write, Write::Revision(_)), "a listing has ended");
            back = Some(e.pending_pass_changed());
            e.ack(token).unwrap();
        }
        back.is_some()
    });
    back.unwrap()
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn each_look_before_the_first_listing_compares_the_folders_of_the_stored_keys() {
    let t = Scratch::new("start-folders");
    t.write(".gitignore", "made/\n");
    t.write(
        "a.test.mjs",
        "import test from 'node:test'; test('a',()=>{});",
    );
    let made = t.0.join("repo/made");
    fs::create_dir(&made).unwrap();
    let evidence = object! {"observed"=>array![object!{"testFile"=>object!{"project"=>"app","path"=>"a.test.mjs"},"paths"=>array![],"directories"=>array!["made"]}]};
    let mut seed = Seed {
        observed: Some(evidence),
        ..Seed::default()
    };
    let copy = |s: &Seed| Seed {
        revision: s.revision,
        rows: s.rows.clone(),
        observed: s.observed.clone(),
        ..Seed::default()
    };
    let mut e = WorktreeEngine::start(t.reg(), copy(&seed), 0).unwrap();
    let mut folders = None;
    until(|| {
        e.step(0, 1_000).unwrap();
        if let Some((token, write)) = e.pending() {
            if matches!(write, Write::Inventory(_)) {
                folders = e.inventory_folders().unwrap();
            }
            e.ack(token).unwrap();
        }
        folders.is_some()
    });
    assert_eq!(folders.as_ref().unwrap().paths, ["made/"]);
    let ledger = e.ledger();
    seed.revision = ledger.number();
    let row = |id| {
        let name = ledger.paths().require(id).unwrap().to_vec();
        (name, ledger.record(id).unwrap().clone())
    };
    seed.rows = ledger.present().map(row).collect();
    e.shutdown().unwrap();

    let mut e = WorktreeEngine::start(t.reg(), copy(&seed), 0).unwrap();
    e.made_with(None, folders.clone());
    assert!(!look(&mut e, 0), "nothing has changed");
    assert!(!look(&mut e, 30_000), "nor before the next look");
    fs::write(made.join("late"), "").unwrap();
    assert!(look(&mut e, 60_000), "a name came after the start");
    e.shutdown().unwrap();

    let mut e = WorktreeEngine::start(t.reg(), copy(&seed), 0).unwrap();
    e.made_with(None, folders);
    assert!(look(&mut e, 0), "it came before this start");
    e.shutdown().unwrap();
}
