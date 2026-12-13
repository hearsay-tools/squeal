use super::*;

const PATCH: &str = "patches/linked/flag.patch";

fn overwrite(path: &str, linked: bool) {
    let t = linked_patch("../other");
    let repo = t.0.join("repo");
    t.write(".gitignore", "other/*\n");
    t.write("other/flag.patch", "n");
    if linked {
        fs::hard_link(repo.join("other/flag.patch"), repo.join("peer")).unwrap();
    } else {
        t.write("peer", "n");
    }
    let test = NEED_FLAG.replace(
        "fs.existsSync('INPUT')",
        &format!("fs.readFileSync('{PATCH}', 'utf8') === 'y'"),
    );
    let mut e = with_test(&t, &test, None, Seed::default());
    wait_started(&t, &mut e);
    let key = e.status().files[0].key.clone();
    e.hold_until(Some(10_000));
    let tmp = t.0.join("tmp");
    let mut observe = |now, value| {
        t.write(path, value);
        e.reconcile();
        e.step(now, 1000 + now as i64).unwrap();
        let (token, Write::Revision(stage)) = e.pending().unwrap() else {
            panic!()
        };
        assert_eq!(stage.number(), Some(now as i64));
        let [change] = stage.changes() else {
            panic!("{stage:?}")
        };
        assert_eq!(e.ledger().paths().require(change.path).unwrap(), b"peer");
        assert!(!change.ignored);
        assert!(e.ack(token + 1).is_err());
        assert_eq!(e.pending().unwrap().0, token);
        e.ack(token).unwrap();
    };
    observe(1, "y");
    fs::write(tmp.join("go"), "").unwrap();
    until(|| fs::read_to_string(tmp.join("seen")).is_ok_and(|s| s == linked.to_string()));
    observe(2, "n");
    fs::write(tmp.join("done"), "").unwrap();
    let batch = result(&mut e, 2);
    assert_eq!(batch.end, End::Completed);
    assert_eq!((batch.run.revision, batch.revision), (0, 2));
    assert_eq!(batch.files[0].key, key);
    if linked {
        check_retry(&t, e, batch, 2);
    } else {
        assert_eq!(batch.files[0].decision, Decision::Accepted);
        assert_eq!(batch.files[0].states[0].outcome, Outcome::Fail);
        assert!(e.status().files[0].current);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn write_through_patch() {
    overwrite(PATCH, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn write_through_peer() {
    overwrite("peer", true);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn equal_bytes_on_another_inode() {
    overwrite("peer", false);
}
