//! 032-1186: a peer learns a new read. No old pass for its reader may
//! survive, but the first exact look here must leave other files alone.
use super::*;

fn first(input: &str, broad: bool, linked: bool) {
    let repo = repo();
    let peer = repo.linked();
    for (root, value) in [
        (&repo.root, "module.exports = 1;"),
        (&peer, "module.exports = 2;"),
    ] {
        fs::write(root.join(".gitignore"), "node_modules/\n.hidden/\n").unwrap();
        fs::create_dir(root.join(".hidden")).unwrap();
        fs::write(root.join(input), value).unwrap();
    }
    if linked {
        fs::rename(peer.join(".hidden"), peer.join("node_modules/other")).unwrap();
        std::os::unix::fs::symlink("node_modules/other", peer.join(".hidden")).unwrap();
    }
    let mut idle = Tree {
        repo: &repo,
        root: &peer,
        j: repo.at(&peer, "idle"),
    };
    let mut producer = Tree {
        repo: &repo,
        root: &repo.root,
        j: repo.start("producer"),
    };
    idle.current();
    producer.current();
    let read = format!(
        "import test from 'node:test'; test('works',async()=>{{await eval('imp'+'ort(\"./{input}\")')}});"
    );
    producer.edit("x.test.mjs", &read);
    producer.current();
    assert_eq!(idle.without_key(), ["x.test.mjs"]);
    idle.proven();
    let before = repo.writer.stats().committed_changes;
    drive(&mut idle.j, |j| {
        matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
    });
    let changed = repo.writer.stats().committed_changes - before;
    assert_eq!(
        idle.without_key().len(),
        if broad { FILES } else { 1 },
        "{input}: {changed} rows written"
    );
    if !broad {
        assert!(changed < FILES as u64, "{changed} rows written");
    }
    commit(&mut idle.j);
    idle.proven();
    let x = |tree: &Tree<'_>| {
        tree.j
            .engine()
            .status()
            .files
            .into_iter()
            .find(|f| f.file.path == "x.test.mjs")
            .unwrap()
    };
    assert_ne!(x(&idle).key, x(&producer).key);
    assert!(!x(&idle).current);
    producer.j.retire().unwrap();
    idle.j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_first_exact_read() {
    first(".hidden/data.cjs", false, false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_first_unseen_read() {
    first(".hidden/data.cjs", false, true);
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_first_config_read() {
    first(".hidden/vitest.config.cjs", true, false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_inventory_waiting_to_publish_misses_two_reads() {
    let repo = repo();
    let peer = repo.linked();
    fs::write(peer.join("m1.cjs"), "module.exports = 2;").unwrap();
    let mut idle = Tree {
        repo: &repo,
        root: &peer,
        j: repo.at(&peer, "idle"),
    };
    let mut producer = Tree {
        repo: &repo,
        root: &repo.root,
        j: repo.start("producer"),
    };
    idle.current();
    producer.current();
    idle.j.engine_mut().reconcile();
    drive(&mut idle.j, |j| {
        matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
    });
    producer.turn(1);
    producer.edit("2.test.mjs", &reads(2));
    producer.current();
    let missing = ["2.test.mjs", "x.test.mjs"];
    assert_eq!(idle.without_key(), missing);
    let before = classified(&idle.id());
    let rows = repo.writer.stats().committed_changes;
    commit(&mut idle.j);
    let changed = repo.writer.stats().committed_changes - rows;
    assert_eq!(idle.without_key(), missing, "{changed} rows written");
    assert_eq!(classified(&idle.id()) - before, 2, "{changed} rows");
    assert!(changed < 40, "{changed} rows");
    idle.proven();
    assert!(!idle.j.engine().control().ready); // ack has already merged the reads
    drive(&mut idle.j, |j| {
        matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
    });
    commit(&mut idle.j);
    idle.proven();
    let x = idle
        .j
        .engine()
        .status()
        .files
        .into_iter()
        .find(|f| f.file.path == "x.test.mjs")
        .unwrap();
    assert!(!x.current);
    producer.j.retire().unwrap();
    idle.j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_registration_does_not_forget_a_verified_inventory() {
    let repo = repo();
    let peer = repo.linked();
    let mut own = Tree {
        repo: &repo,
        root: &repo.root,
        j: repo.start("own"),
    };
    own.current();
    let keys = |tree: &Tree<'_>| {
        tree.j
            .engine()
            .status()
            .files
            .into_iter()
            .map(|f| (f.file.path, f.key))
            .collect::<BTreeMap<_, _>>()
    };
    let mut random = Random::seeded(1199);
    for i in 0..6 {
        let idle = repo.at(&peer, &format!("idle{i}"));
        let mut kept = keys(&own);
        let name = format!("{}.test.mjs", 1 + random.below(FILES - 1));
        let edit = format!("{}\n// step {i}", reads(random.below(9)));
        assert_eq!(own.edit(&name, &edit), std::slice::from_ref(&name));
        kept.remove(&name);
        own.proven();
        own.current();
        let warm = keys(&own);
        idle.retire().unwrap();
        own.j.retire().unwrap();
        own.j = repo.start(&format!("cold{i}"));
        own.current();
        own.proven();
        let cold = keys(&own);
        assert_eq!(warm, cold);
        for (file, key) in kept {
            assert_eq!(key, cold[&file], "step {i}: {file}");
        }
    }
    own.j.retire().unwrap();
}
