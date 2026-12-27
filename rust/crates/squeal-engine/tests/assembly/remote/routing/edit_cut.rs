//! 032-553: every file an edit reached on a lane was the edit's own work.
use super::*;
use squeal_scheduler::Kind;

const EDITED: &str = "c12.test.mjs";
const NAMESAKE: &str = "n.test.mjs";
/// The only readers of `other.mjs`, which has no namesake.
const BARE: [&str; 2] = ["y.test.mjs", "z.test.mjs"];

fn importers() -> Vec<String> {
    (0..13).map(|n| format!("c{n:02}.test.mjs")).collect()
}

fn names(files: &[String]) -> Value {
    Value::Array(files.iter().map(|f| f.as_str().into()).collect())
}

/// Edit two sources and one test file at once. Return the edit tiers.
/// Every other file runs as catch-up.
fn edit(t: &Scratch, more: &[(&str, Value)]) -> Vec<Vec<String>> {
    let through: Vec<_> = (0..6).map(|n| format!("0{n}.test.mjs")).collect();
    let bare = BARE.map(String::from);
    let mut n = importers();
    n.push(NAMESAKE.into());
    let files = [&through[..], &n[..], &bare[..]].concat();
    for name in &files {
        t.write(name, "import test from 'node:test';test('works',()=>{})");
    }
    t.write("other.mjs", "export default 1;");
    let mut peer = squeal_json::Object::new();
    peer.insert("files", names(&files));
    peer.insert("imports", true);
    peer.insert("trace", true);
    peer.insert(
        "graph",
        object! {"n.mjs"=>names(&n), "other.mjs"=>names(&bare)},
    );
    peer.insert("through", object! {"n.mjs"=>names(&through)});
    for (key, value) in more {
        peer.insert(*key, value.clone());
    }
    let mut e = setup(t, lane("box", "not-run"), peer.into());
    e.wake_remote(true).unwrap();
    until(|| {
        pump(&mut e, 0);
        let s = e.status();
        !s.running && s.files.len() == files.len() && s.files.iter().all(|f| f.current)
    });
    t.write("n.mjs", "export default 2;");
    t.write("other.mjs", "export default 2;");
    t.write(
        EDITED,
        "import test from 'node:test';test('works',()=>{});//",
    );
    e.reconcile();
    let mut tiers: Vec<Vec<String>> = vec![];
    let mut caught = 0;
    until(|| {
        e.step(0, 1_000).unwrap();
        if let Some((token, write)) = e.pending() {
            if let Write::Results(batch) = write {
                let files = batch.files.iter().map(|r| r.file.path.clone());
                // The first run is the one that this result is of.
                match e.active_tiers().next().unwrap().kind {
                    Kind::Edit => tiers.push(files.collect()),
                    _ => caught += files.count(),
                }
            }
            e.ack(token).unwrap();
        }
        tiers.concat().len() + caught == files.len()
    });
    e.shutdown().unwrap();
    tiers
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_on_a_lane_runs_its_own_files_and_the_shortest_importers_first() {
    // With the walks of the last listing, and without them.
    for relist in [false, true] {
        let t = Scratch::new(if relist { "relist" } else { "kept" });
        let tiers = edit(&t, &[("relist", relist.into())]);
        assert!(tiers[0].iter().any(|f| f == EDITED), "{tiers:?}");
        let mut own = tiers.concat();
        own.sort();
        let mut expected = importers()[..4].to_vec();
        expected.extend([EDITED, NAMESAKE, BARE[0], BARE[1]].map(String::from));
        assert_eq!(own, expected);
    }
}

/// Walks without their imports cannot say what an edit reaches, so the lane is
/// asked (032-959).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_lane_without_an_answer_leaves_the_edit_uncut() {
    let t = Scratch::new("silent");
    let tiers = edit(&t, &[("imports", false.into()), ("answers", 0.into())]);
    assert!(tiers[0].iter().any(|f| f == EDITED), "{tiers:?}");
    assert_eq!(tiers.concat().len(), 22);
}

/// The direct importers of both sources stand in for those of `other.mjs`.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_lane_that_cannot_place_one_source_keeps_every_direct_importer() {
    let t = Scratch::new("half");
    let tiers = edit(&t, &[("imports", false.into()), ("answers", 1.into())]);
    let own = tiers.concat();
    for file in importers()
        .iter()
        .map(String::as_str)
        .chain([NAMESAKE])
        .chain(BARE)
    {
        assert!(own.iter().any(|f| f == file), "{file}: {own:?}");
    }
    // And the four shortest of the other readers.
    assert_eq!(own.len(), 20);
}
