use super::*;
use squeal_json::{Object, Value, object, to_string};
use squeal_remote::{
    blob_cache::BlobCache,
    tree_wire::{LOG_BYTES, RemoteRunOptions},
};

#[test]
fn materializes_git_files_and_removes_only_synced_paths() {
    let d = tempdir().unwrap();
    let r = d.path().join("root");
    let e = env(&r);
    put(&r, "bin/run", "go");
    put(&r, "deleted", "old");
    put(&r, "a", "x");
    symlink("a", r.join("link")).unwrap();
    fs::set_permissions(r.join("bin/run"), fs::Permissions::from_mode(0o755)).unwrap();
    commit(&e);
    let mut entries = tree_entries(&e).unwrap();
    entries.retain(|f| f.path != "deleted");
    entries.push(file("new", "new").0);
    for p in ["bin/run", "deleted", "a", "link"] {
        fs::remove_file(r.join(p)).unwrap()
    }
    let mut h = host(&r);
    assert_eq!(h.tree(&entries, None).unwrap().missing, names(&["new"]));
    assert!(r.join("bin/run").metadata().unwrap().permissions().mode() & 0o111 != 0);
    assert_eq!(fs::read_link(r.join("link")).unwrap(), Path::new("a"));
    assert!(!r.join("deleted").exists());
    assert_eq!(
        h.blobs(&names(&["a", "link", "new"])),
        object! {"a"=>tree_blob(b"x"),"link"=>tree_blob(b"a"),"new"=>Value::Null}
            .as_object()
            .unwrap()
            .clone()
    );
    put(&r, "made", "test");
    let mut sibling = host(&r);
    sibling.write(&pack_files(&[file("theirs", "t")])).unwrap();
    assert_eq!(
        h.unsynced(&names(&["a", "made", "theirs"])),
        names(&["made"])
    );
    h.tree(&[], None).unwrap();
    h.write(&TreeWrite {
        removed: names(&["made"]),
        ..Default::default()
    })
    .unwrap();
    assert!(r.join("made").exists());
    assert!(!r.join("a").exists());
    assert!(!r.join("link").is_symlink());
}

#[test]
fn refuses_invalid_writes_and_does_not_remove_through_a_replaced_parent() {
    let d = tempdir().unwrap();
    let r = d.path().join("root");
    let mut h = host(&r);
    for path in ["../escape", "/abs", ".git/config", "bad/../x", ""] {
        assert!(
            h.write(&pack_files(&[file(path, "x")]))
                .unwrap_err()
                .to_string()
                .contains("leaves the root")
        );
    }
    let mut bad = pack_files(&[file("a", "a")]);
    bad.files[0].entry.blob = "wrong".into();
    assert!(
        h.write(&bad)
            .unwrap_err()
            .to_string()
            .contains("do not match their blob id")
    );
    h.write(&pack_files(&[file("dir/a", "a")])).unwrap();
    fs::remove_dir_all(r.join("dir")).unwrap();
    put(d.path(), "outside/a", "kept");
    symlink(d.path().join("outside"), r.join("dir")).unwrap();
    assert!(
        h.write(&pack_files(&[file("dir/sub/a", "b")]))
            .unwrap_err()
            .to_string()
            .contains("outside the root through a link")
    );
    assert!(!d.path().join("outside/sub").exists());
    assert!(
        h.write(&TreeWrite {
            removed: names(&["dir/a"]),
            ..Default::default()
        })
        .is_err()
    );
    assert_eq!(
        fs::read_to_string(d.path().join("outside/a")).unwrap(),
        "kept"
    );
}

#[test]
fn regular_files_only_at_their_own_paths() {
    let d = tempdir().unwrap();
    let r = d.path().join("root");
    let h = host(&r);
    put(&r, "sub/file", "ok");
    symlink("sub/file", r.join("link")).unwrap();
    symlink("sub", r.join("dirlink")).unwrap();
    let paths = names(&[
        "sub/file",
        "sub",
        "gone",
        "link",
        "dirlink",
        "../outside",
        "/abs",
        ".git/config",
    ]);
    assert_eq!(h.unmade(&paths), paths[1..]);
    assert!(h.unmade(&[]).is_empty());
}

#[test]
fn selected_inputs_stay_fixed_across_a_resend_and_a_later_add() {
    let d = tempdir().unwrap();
    let e = env(&d.path().join("local"));
    let r = e.root();
    put(r, "ci/lib.sh", "lib");
    put(r, ".gitignore", "ci/ignored.sh\n");
    commit(&e);
    let mut h = host(&d.path().join("remote/root"));
    let entries = tree_entries(&e).unwrap();
    let missing = h.tree(&entries, None).unwrap().missing;
    let send = |h: &mut TreeHost, paths: &[JsString]| {
        for w in writes_for(r, paths, &tree_paths_for(&e, paths).unwrap(), WRITE_BYTES) {
            h.write(&w).unwrap()
        }
    };
    let mut cache = BlobCache::new(r);
    let mut proof = |selection: &[&str]| -> Object {
        let blobs = cache.blobs(selection);
        selection
            .iter()
            .map(|&s| (s, blobs[s.as_bytes()].clone()))
            .collect()
    };
    let selected = proof(&["ci/lib.sh"]);
    put(r, "ci/args.sh", "new");
    send(&mut h, &missing);
    assert!(!h.root().join("ci/args.sh").exists());
    put(h.root(), "ci/lib.sh", "changed");
    let repair = h.differing(&selected);
    assert_eq!(repair, names(&["ci/lib.sh"]));
    send(&mut h, &repair);
    assert!(h.differing(&selected).is_empty());
    let options = RemoteRunOptions {
        expected: Some(selected),
        ..Default::default()
    };
    assert_eq!(
        to_string(&options.json()),
        format!(
            "{{\"expected\":{{\"ci/lib.sh\":\"{}\"}}}}",
            tree_blob(b"lib")
        )
    );
    let next = proof(&["ci/lib.sh", "ci/args.sh"]);
    let repair = h.differing(&next);
    assert_eq!(repair, names(&["ci/args.sh"]));
    send(&mut h, &repair);
    assert!(h.differing(&next).is_empty());
    put(r, "ci/ignored.sh", "ignored");
    put(h.root(), "ci/made.sh", "remote only");
    let unproven = proof(&["ci/ignored.sh", "ci/made.sh"]);
    let diff = h.differing(&unproven);
    assert_eq!(diff, names(&["ci/ignored.sh", "ci/made.sh"]));
    assert_eq!(h.unsynced(&diff), diff);
    send(&mut h, &diff);
    assert_eq!(h.differing(&unproven), diff);
}

#[test]
fn run_logs_keep_live_hosts_and_tail_bytes() {
    let d = tempdir().unwrap();
    let r = d.path().join("root");
    let mut h = host(&r);
    let live = format!(
        "runs/{}-live/log",
        rustix::process::getppid().unwrap().as_raw_nonzero()
    );
    put(d.path(), &live, "log");
    put(d.path(), "runs/999999999-ended/log", "gone");
    let first = h.run_dir(&"a/b🔥".into()).unwrap();
    assert!(first.to_str().unwrap().ends_with("-a_b__"));
    let second = h.run_dir(&"2".into()).unwrap();
    assert!(first.exists());
    assert!(!d.path().join("runs/999999999-ended").exists());
    put(
        &first,
        "nested/a",
        &format!("drop{}", "a".repeat(LOG_BYTES)),
    );
    let logs = h.logs(&first).unwrap();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].name, "nested/a");
    assert_eq!(
        logs[0].data,
        squeal_keys::digest::base64(&vec![b'a'; LOG_BYTES]).as_str()
    );
    h.run_dir(&"3".into()).unwrap();
    assert!(!first.exists());
    assert!(second.exists());
    assert!(d.path().join(live).exists());
}

// Spec 032 D14/D15, Wave 9.5b B5: sorted siblings (Node 26) are canonical
// even on Node 22, whose recursive readdir visited b before a in the probe.
const EVENTS_A: &str = "node-test/a/events-0.ndjson";
const EVENTS_B: &str = "node-test/b/events-0.ndjson";

#[test]
fn run_logs_below_cap_return_both_projects_in_sorted_order() {
    let d = tempdir().unwrap();
    let mut h = host(&d.path().join("root"));
    let dir = h.run_dir(&"small".into()).unwrap();
    put(&dir, EVENTS_B, "b");
    put(&dir, EVENTS_A, "a");
    let logs = h.logs(&dir).unwrap();
    assert_eq!(logs.len(), 2);
    assert_eq!(logs[0].name, EVENTS_A);
    assert_eq!(logs[0].data, "YQ==");
    assert_eq!(logs[1].name, EVENTS_B);
    assert_eq!(logs[1].data, "Yg==");
}

#[test]
fn run_logs_above_cap_spend_the_budget_on_the_first_sorted_project() {
    let d = tempdir().unwrap();
    let mut h = host(&d.path().join("root"));
    let dir = h.run_dir(&"large".into()).unwrap();
    assert_eq!(LOG_BYTES, 2 * 1024 * 1024);
    put(&dir, EVENTS_B, &"b".repeat(LOG_BYTES));
    put(&dir, EVENTS_A, &"a".repeat(LOG_BYTES));
    let logs = h.logs(&dir).unwrap();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].name, EVENTS_A);
    assert_eq!(
        logs[0].data,
        squeal_keys::digest::base64(&vec![b'a'; LOG_BYTES]).as_str()
    );
}
