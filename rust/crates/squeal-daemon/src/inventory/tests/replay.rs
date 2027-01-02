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
            // Often a folder is known for some time before a run lists all of it.
            let whole = match random.below(3) {
                0 => vec![name.as_str()],
                _ => vec![],
            };
            let row = object! {
                "testFile"=>object!{"project"=>project,"path"=>file},
                "paths"=>array![&name,path,&name], "directories"=>array!["", &name],
                "recursive"=>whole, "direct"=>array![&name], "modules"=>array![path],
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
    publish(&mut db, &mut restarted, names(5 * 1024));
    assert_eq!(restarted.since(20, 21).err(), Some("budget"));
}

/// Names of 1 KiB each, all new.
fn names(count: usize) -> Delta {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let next = || NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let names = (0..count).map(|_| format!("{:0>1024}", next()));
    let names: Vec<_> = names.collect();
    let read = object! {"environmentObserved"=>array![object!{"project"=>"app","paths"=>names}]};
    Delta::new(Some(&read), vec![]).unwrap()
}

#[test]
fn one_large_step_is_kept_and_all_together_have_the_limit() {
    let mut db = database();
    let mut history = History::default();
    publish(&mut db, &mut history, names(1));
    publish(&mut db, &mut history, names(1024));
    assert_eq!(history.since(0, 2).unwrap().len(), 2);
    // The fourth large one takes the place of the oldest ones.
    for _ in 0..3 {
        publish(&mut db, &mut history, names(1024));
    }
    assert_eq!(history.since(0, 5).err(), Some("expired"));
    assert_eq!(history.since(1, 5).err(), Some("expired"));
    assert_eq!(history.since(2, 5).unwrap().len(), 3);
}

#[test]
fn a_folder_that_was_known_before_it_was_listed_whole_needs_no_full_union() {
    let step = |file: &str, folder: &str, listed: bool| {
        let mut db = database();
        let mut history = History::default();
        for whole in [vec![], vec![folder]] {
            let named = if whole.is_empty() || listed {
                vec![folder]
            } else {
                vec![]
            };
            let row = object! {
                "testFile"=>object!{"project"=>"app","path"=>file},
                "directories"=>named,"recursive"=>whole
            };
            let delta = Delta::new(Some(&object! {"observed"=>array![row]}), vec![]).unwrap();
            publish(&mut db, &mut history, delta);
        }
        assert_eq!(load(&db.transaction().unwrap()).unwrap().stamp, 2);
        history.since(1, 2).map(|steps| {
            let [step] = &steps[..] else {
                panic!("one step")
            };
            let row = step.observed.as_ref().unwrap()["observed"][0].clone();
            assert_eq!(row["directories"], array![folder]);
            assert_eq!(row["recursive"], array![folder]);
        })
    };
    step("a.js", "src", true).unwrap();
    step("a.js", "", true).unwrap();
    // Nothing in this write says that the store has the folder itself.
    assert_eq!(step("a.js", "src", false).err(), Some("recursive"));
    // Whoever takes this one in forgets the names that the step does not have.
    assert!(step("a.js", "a.js/1", true).is_err());
}

/// Worktrees that commit in turn and read at other times than they commit:
/// commits cross, names are forgotten and taught again between two reads, and
/// some commits are rolled back. Whoever follows the steps then has what a full
/// read gives, and whoever cannot is told so.
#[test]
fn readers_that_lag_and_cross_hold_what_a_full_read_gives() {
    let (mut followed, mut whole) = (0, std::collections::BTreeMap::new());
    for seed in 0..40 {
        let mut random = Random::seeded(1332 + seed);
        let mut owner = database();
        let mut history = History::default();
        let mut readers: Vec<_> = (0..3).map(|_| (database(), 0)).collect();
        for _ in 0..60 {
            let file = random.of(&["one.js", "two.js"]);
            let name = format!("i{}", random.below(6));
            let few = |random: &mut Random| match random.below(3) {
                0 => vec![name.clone()],
                _ => vec![],
            };
            let (paths, mut dirs) = (few(&mut random), few(&mut random));
            let below = few(&mut random);
            dirs.extend(below.clone());
            let mut row = object! {
                "testFile"=>object!{"project"=>"app","path"=>file},"paths"=>paths,
                "directories"=>dirs,"recursive"=>below,"modules"=>few(&mut random),
            };
            if random.below(12) == 0 {
                let mark = format!("{file}/{}", random.below(3));
                row = object! {
                    "testFile"=>object!{"project"=>"app","path"=>file},"directories"=>array![&*mark],
                    "forgotten"=>object!{"mark"=>&*mark,"paths"=>array![&*name]}
                };
            }
            let delta = Delta::new(Some(&object! {"observed"=>array![row]}), vec![]).unwrap();
            if random.below(8) == 0 {
                let tx = owner.transaction().unwrap();
                delta
                    .merge_projects(&tx, &mut Additions::default())
                    .unwrap();
                tx.rollback().unwrap();
            } else {
                publish(&mut owner, &mut history, delta);
            }
            if random.below(40) == 0 {
                history = History::default(); // A new writer.
            }
            let (held, applied) = &mut readers[random.below(3)];
            let full = load(&owner.transaction().unwrap()).unwrap();
            if full.stamp == *applied || random.below(2) == 0 {
                continue;
            }
            let tx = held.transaction().unwrap();
            match history.since(*applied, full.stamp) {
                Ok(steps) => {
                    followed += 1;
                    for step in steps {
                        let delta = Delta::new(step.observed.as_ref(), step.globs.clone());
                        delta.unwrap().merge(&tx).unwrap();
                    }
                }
                Err(why) => {
                    *whole.entry(why).or_insert(0) += 1;
                    tx.execute("DELETE FROM meta", []).unwrap();
                    let delta = Delta::new(full.observed.as_ref(), vec![]).unwrap();
                    delta.merge(&tx).unwrap();
                }
            }
            *applied = full.stamp;
            assert_eq!(load(&tx).unwrap().observed, full.observed, "seed {seed}");
            tx.commit().unwrap();
        }
    }
    assert!(followed > 200, "{followed} {whole:?}");
    assert!(whole["forget"] > 20 && whole["gap"] > 5, "{whole:?}");
    assert!(!whole.contains_key("recursive"), "{whole:?}");
}

/// What `names` of this many bytes each cost: 512 + "app" for the first one, 64
/// and its own length for each.
#[test]
fn the_limit_is_exact_for_one_step_and_for_all_together() {
    const LIMIT: usize = 4 * 1024 * 1024;
    let costs = |cost: usize| {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = format!("{n:08}{}", "x".repeat(cost - 512 - 3 - 64 - 8));
        let read = object! {"environmentObserved"=>array![object!{"project"=>"app","paths"=>array![name]}]};
        Delta::new(Some(&read), vec![]).unwrap()
    };
    for (cost, kept) in [(LIMIT - 1, true), (LIMIT, false)] {
        let (mut db, mut history) = (database(), History::default());
        publish(&mut db, &mut history, costs(cost));
        assert_eq!(history.since(0, 1).err(), (!kept).then_some("budget"));
    }
    for (last, kept) in [(LIMIT / 4, true), (LIMIT / 4 + 1, false)] {
        let (mut db, mut history) = (database(), History::default());
        for cost in [LIMIT / 4, LIMIT / 4, LIMIT / 4, last] {
            publish(&mut db, &mut history, costs(cost));
        }
        assert_eq!(history.since(0, 4).err(), (!kept).then_some("expired"));
        assert_eq!(history.since(1, 4).unwrap().len(), 3);
    }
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
