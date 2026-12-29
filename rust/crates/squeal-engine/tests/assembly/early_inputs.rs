//! 032-1153: a newly reported read can share the next whole look, never
//! the old key. Keep the clock still: a debounced hint cannot save a fence.
use super::*;
use squeal_json::Value;

fn project(label: &str) -> Scratch {
    let t = Scratch::new(label);
    discovery::install(&t);
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['a.test.mjs']}};",
    );
    t.write("a.test.mjs", "import {it,expect} from 'vitest';import fs from 'node:fs';it('read',()=>expect(fs.readFileSync('facts.txt','utf8')).toBe('one'));");
    t.write("facts.txt", "one");
    t.write("other.txt", "two");
    assert!(
        Command::new("/usr/bin/git")
            .env_clear()
            .current_dir(t.0.join("repo"))
            .args(["add", "."])
            .status()
            .unwrap()
            .success()
    );
    t
}

fn read(paths: &[&str], directories: &[&str]) -> Value {
    object! {"observed"=>array![object!{
        "testFile"=>object!{"project"=>"","path"=>"a.test.mjs"},
        "paths"=>paths.to_vec(), "directories"=>directories.to_vec()
    }]}
}

/// Count acknowledged looks up to the next inventory. Include the exact
/// registration in comparisons: a matching key alone cannot prove it.
fn published(e: &mut WorktreeEngine) -> (usize, String, Vec<Vec<u8>>) {
    let mut looks = 0;
    let mut names = vec![];
    until_in(30, || {
        e.step(0, 1000).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.control());
        let Some((token, write)) = e.pending() else {
            return false;
        };
        let done = match write {
            Write::Revision(_) => {
                looks += 1;
                false
            }
            Write::Inventory(_) => {
                names = e.inventory_inputs().unwrap().names;
                names.sort();
                true
            }
            Write::Results(_) => panic!("a result before the inventory"),
        };
        e.ack(token).unwrap();
        done
    });
    (looks, e.status().files[0].key.clone(), names)
}
fn held(t: &Scratch, observed: Option<Value>) -> WorktreeEngine {
    let mut e = WorktreeEngine::start(
        t.reg(),
        Seed {
            observed,
            ..Seed::default()
        },
        0,
    )
    .unwrap();
    e.hold_until(Some(u64::MAX));
    e
}
fn peer(t: &Scratch, report: &Value) -> WorktreeEngine {
    let mut e = held(t, None);
    published(&mut e);
    assert!(e.merge_shared(Some(report), &[]).unwrap());
    assert!(!e.control().ready);
    e
}
fn compare(t: &Scratch, mut e: WorktreeEngine, report: Value) -> usize {
    let (looks, key, names) = published(&mut e);
    e.shutdown().unwrap();
    let mut cold = held(t, Some(report));
    let (_, fresh, exact) = published(&mut cold);
    cold.shutdown().unwrap();
    assert_eq!(names, exact);
    assert_eq!(key, fresh);
    looks
}
fn first_look(e: &mut WorktreeEngine) -> u64 {
    until(|| {
        e.step(0, 1000).unwrap();
        e.pending().is_some()
    });
    let Some((token, Write::Revision(_))) = e.pending() else {
        panic!("no registration look")
    };
    token
}
fn owner(t: &Scratch) -> WorktreeEngine {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until_in(30, || {
        assert!(pump(&mut e, 0).is_none());
        e.learned().is_some()
    });
    assert!(e.learned().unwrap().to_string().contains("facts.txt"));
    e
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn peer_read_keeps_both_the_reattachment_and_discovery_fences() {
    let t = project("peer");
    let report = read(&["facts.txt"], &[]);
    let e = peer(&t, &report);
    assert_eq!(compare(&t, e, report), 3);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn own_read_uses_the_same_three_looks() {
    let t = project("own");
    let mut e = owner(&t);
    let (looks, _, names) = published(&mut e);
    assert!(names.iter().any(|name| name == b"facts.txt"));
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
    assert_eq!(looks, 3);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn write_before_or_during_registration_replacement_and_deletion_bar_the_result() {
    for edit in ["before", "during", "replace", "delete"] {
        let t = project(edit);
        let mut e = owner(&t);
        let token = (edit != "before").then(|| first_look(&mut e));
        let file = t.0.join("repo/facts.txt");
        match edit {
            "replace" => fs::rename(t.0.join("repo/other.txt"), file).unwrap(),
            "delete" => fs::remove_file(file).unwrap(),
            _ => t.write("facts.txt", "changed"),
        }
        if let Some(token) = token {
            e.ack(token).unwrap();
        }
        let old = result(&mut e, 0);
        let expected = if edit == "delete" {
            Decision::Unstable
        } else {
            Decision::Stale
        };
        assert_eq!(old.files[0].decision, expected, "{edit}: {old:?}");
        assert!(old.files[0].states.is_empty());
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn other_kinds_of_input_agree_with_a_fresh_plan() {
    for name in ["absent", "ignored", "link", "listing", "../outside"] {
        let t = project("special");
        t.write(".gitignore", "node_modules/\nignored\n");
        t.write("ignored", "stored");
        std::os::unix::fs::symlink("other.txt", t.0.join("repo/link")).unwrap();
        fs::create_dir(t.0.join("repo/listing")).unwrap();
        t.write("listing/file", "listed");
        t.write("../outside", "not here");
        let report = if name == "listing" {
            read(&["facts.txt"], &[name])
        } else {
            read(&["facts.txt", name], &[])
        };
        compare(&t, peer(&t, &report), report);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_peers_grow_before_one_publication() {
    let t = project("two");
    let mut e = peer(&t, &read(&["facts.txt"], &[]));
    let token = first_look(&mut e);
    e.ack(token).unwrap();
    assert!(
        e.merge_shared(Some(&read(&["other.txt"], &[])), &[])
            .unwrap()
    );
    compare(&t, e, read(&["facts.txt", "other.txt"], &[]));
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn plan_rejects_the_new_name_when_runtime_inputs_are_off() {
    let t = project("reject");
    t.write(
        "squeal.config.json",
        r#"{"observe":{"runtimeInputs":false},"coverage":{"enabled":false}}"#,
    );
    let report = read(&["facts.txt"], &[]);
    compare(&t, peer(&t, &report), report);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn lost_watch_during_registration_still_rearms() {
    let t = project("lost");
    let report = read(&["facts.txt"], &[]);
    let mut e = peer(&t, &report);
    let root = t.0.join("repo");
    let moved = t.0.join("moved");
    fs::rename(&root, &moved).unwrap();
    fs::write(moved.join("facts.txt"), "changed").unwrap();
    fs::rename(&moved, &root).unwrap();
    let token = first_look(&mut e);
    e.ack(token).unwrap();
    assert!(e.control().last_loss.is_some(), "{:?}", e.control());
    compare(&t, e, report);
}
