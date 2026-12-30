use super::*;
use crate::inventory::replay::{Additions, History};
use crate::random::Random;

fn publish(db: &mut Connection, history: &mut History, delta: Delta) -> Growth {
    let tx = db.transaction().unwrap();
    let mut added = Additions::default();
    let (growth, _) = delta.merge_projects(&tx, &mut added).unwrap();
    tx.commit().unwrap();
    if let Some(step) = added.step(growth) {
        *history = history.next(step);
    }
    growth
}

#[test]
fn replay_over_random_gaps_matches_full_load_for_every_family() {
    let mut random = Random::seeded(1113);
    let (mut owner, mut peer) = (database(), database());
    let mut history = History::default();
    let mut applied = 0;
    for _ in 0..50 {
        let mut stamp = applied;
        for _ in 0..=random.below(8) {
            let project = random.of(&["p", "app.ui", ""]);
            let file = random.of(&["one.js", "two.js"]);
            let name = format!("i{}", random.below(24));
            let path = random.of(&["😀", "../input", "simple"]);
            let row = object! {
                "testFile"=>object!{"project"=>project,"path"=>file},
                "paths"=>array![&name,path,&name], "directories"=>array!["", &name],
                "recursive"=>array![&name], "direct"=>array![&name], "modules"=>array![path],
                "rewritten"=>array!["generated"]
            };
            let report = object! {
                "observed"=>array![row],
                "environmentObserved"=>array![object!{"project"=>project,"paths"=>array![&name]}]
            };
            let glob = GlobListings {
                project: project.into(),
                module: file.into(),
                listings: vec!["./".into(), format!("{name}/")],
            };
            let delta = Delta::new(Some(&report), vec![glob]).unwrap();
            stamp = publish(&mut owner, &mut history, delta).after;
        }
        let held = peer.transaction().unwrap();
        if applied != stamp {
            for step in history.since(applied, stamp).unwrap() {
                let delta = Delta::new(step.observed.as_ref(), step.globs.clone()).unwrap();
                assert_eq!(delta.merge(&held).unwrap().after, step.stamp);
            }
        }
        let expected = load(&owner.transaction().unwrap()).unwrap();
        let actual = load(&held).unwrap();
        assert_eq!(actual.stamp, expected.stamp);
        assert_eq!(actual.observed, expected.observed);
        assert_eq!(actual.globs, expected.globs);
        held.commit().unwrap();
        applied = stamp;
    }
}

#[test]
fn expired_missing_large_and_nonmonotone_steps_cannot_be_replayed() {
    let mut db = database();
    let mut history = History::default();
    for i in 0..17 {
        publish(&mut db, &mut history, delta(&format!("x{i}")));
    }
    assert_eq!(history.since(0, 17).err(), Some("expired"));
    assert_eq!(history.since(1, 17).unwrap().len(), 16);
    assert_eq!(history.since(16, 18).err(), Some("gap"));
    let mut restarted = History::default();
    assert!(restarted.since(16, 17).is_err());
    let tx = db.transaction().unwrap();
    delta("gap").merge(&tx).unwrap();
    tx.commit().unwrap();
    publish(&mut db, &mut history, delta("after"));
    assert_eq!(history.since(16, 19).err(), Some("gap"));
    assert_eq!(history.since(18, 19).unwrap().len(), 1);
    let row = object! {
        "testFile"=>object!{"project"=>"app.ui","path"=>"a.js"},
        "directories"=>array!["a.js/1"],"forgotten"=>object!{"mark"=>"a.js/1","paths"=>array!["generated"]}
    };
    let forget = Delta::new(Some(&object! {"observed"=>array![row]}), vec![]).unwrap();
    publish(&mut db, &mut history, forget);
    assert_eq!(history.since(19, 20).err(), Some("forget"));
    let big = object! {"environmentObserved"=>array![object!{"project"=>"app","paths"=>(0..4500).map(|i|format!("p{i}")).collect::<Vec<_>>()}]};
    publish(
        &mut db,
        &mut restarted,
        Delta::new(Some(&big), vec![]).unwrap(),
    );
    assert_eq!(restarted.since(20, 21).err(), Some("budget"));
}

#[test]
fn a_recursive_promotion_needs_the_directory_from_the_full_union() {
    let mut db = database();
    let mut history = History::default();
    for recursive in [vec![], vec!["src"]] {
        let row = object! {
            "testFile"=>object!{"project"=>"app","path"=>"a.js"},
            "directories"=>array!["src"],"recursive"=>recursive
        };
        let delta = Delta::new(Some(&object! {"observed"=>array![row]}), vec![]).unwrap();
        publish(&mut db, &mut history, delta);
    }
    assert_eq!(history.since(1, 2).err(), Some("recursive"));
    assert_eq!(load(&db.transaction().unwrap()).unwrap().stamp, 2);
}

#[cfg(debug_assertions)]
#[test]
fn declarations_cover_project_and_withdrawal_stamps_even_without_growth() {
    use crate::inventory::replay::digest;
    let mut db = database();
    let tx = db.transaction().unwrap();
    for key in [
        "dev.inventory.project.app.ui",
        "dev.inventory.withdrawn.peer",
        "dev.inventory.withdrawn.own",
    ] {
        tx.execute("INSERT INTO meta VALUES (?, '1')", [key])
            .unwrap();
        let before = digest(&tx, "own").unwrap();
        tx.execute("UPDATE meta SET value='2' WHERE key=?", [key])
            .unwrap();
        let after = digest(&tx, "own").unwrap();
        assert!(before != after, "unchanged digest for {key}");
        assert_eq!(before.shared == after.shared, key.ends_with(".own"));
    }
}
