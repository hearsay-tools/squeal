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
