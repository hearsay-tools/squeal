use super::{
    children::{self, Family},
    fixture::{Root, Server, invoke, linked_short_exit},
};
use rusqlite::{Connection, OpenFlags, params};
use squeal_daemon::{launch::ServerGuard, scratch::Scratch};
use squeal_json::Value;
use squeal_store::{StoreKind, layout::worktree_id_for};
use std::{fs, path::Path};

fn db(s: &Scratch) -> Connection {
    Connection::open_with_flags(
        s.database(StoreKind::Main).unwrap(),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .unwrap()
}

fn sentinels(live: &Path, create: bool) {
    if create {
        fs::create_dir(live).unwrap();
    }
    for kind in StoreKind::ALL {
        let file = live.join(kind.file_name());
        if create {
            fs::write(&file, kind.file_name()).unwrap();
        }
        assert_eq!(fs::read_to_string(file).unwrap(), kind.file_name());
    }
    assert_eq!(fs::read_dir(live).unwrap().count(), 3);
}

fn identity(s: &Scratch, f: &Family, r: &Root) {
    let tmp = r.temp(&f.owners);
    let text = fs::read_to_string(tmp.join("identity")).unwrap();
    let actual = squeal_json::parse(&text).unwrap();
    assert_eq!(actual[0], r.name());
    assert_eq!(actual[1], r.version.as_str());
    assert_eq!(actual[2], tmp.to_str().unwrap());
    let version: String = db(s)
        .query_row(
            "SELECT json_extract(e.descriptor,'$.nodeVersion') FROM worktree_environment_hashes h
         JOIN environments e USING(hash) WHERE worktree_id=? AND project='app'",
            [worktree_id_for(&r.path).unwrap()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(version, r.version);
}

#[track_caller]
fn current(
    s: &Scratch,
    d: &Server,
    r: &Root,
    revision: i64,
    fail: i64,
    notifications: i64,
) -> Value {
    let mut v = r.until(d, |v| {
        let file = &v["files"][0];
        v["observation"]["revision"] == revision
            // A new failure stands at once, and the file runs once more.
            && file["looksAgain"].as_bool().is_none()
            && (file["current"].as_bool() == Some(true)
                || (v["observation"]["quiet"].as_bool() == Some(true)
                    && file["known"]["revision"] == revision))
    });
    // The unused deadline stays due after an edit wakes a quiet root. Wait
    // passively for the run, then reopen its inventory if it retired on ack.
    if v["observation"]["quiet"].as_bool() == Some(true) {
        let known = v["files"][0]["known"].clone();
        v = r.snapshot(d, "refresh");
        assert_eq!(v["files"][0]["known"], known);
    }
    assert_eq!(v["observation"]["revision"], revision);
    let file = &v["files"][0];
    assert_eq!(file["current"].as_bool(), Some(true));
    let known = &file["known"];
    assert_eq!(file["phase"], "settled");
    assert_eq!(file["path"], "x.test.mjs");
    assert_eq!(known["revision"], revision, "{v:?}");
    assert_eq!(known["fail"], fail, "{v:?}");
    assert_eq!(known["pass"], 2 - fail);
    assert_eq!(known["unknown"], 0);
    assert_eq!(known["skip"], 0);
    assert_eq!(v["observation"]["notifications"], notifications);
    let counts: (i64, i64) = db(s)
        .query_row(
            "SELECT count(*),sum(r.outcome='fail') FROM results r JOIN test_file_keys k USING(worktree_id,key)
         WHERE worktree_id=? AND r.run_id=? AND r.revision=? AND k.key=?",
            params![
                worktree_id_for(&r.path).unwrap(),
                known["runId"].as_str().unwrap(),
                revision,
                file["key"].as_str().unwrap()
            ],
            |row| Ok((row.get(0)?,row.get(1)?)),
        )
        .unwrap();
    assert_eq!(counts, (2, fail));
    v
}

fn changes(s: &Scratch, d: &Server, a: &Root) {
    let mut keys = vec![];
    for (rev, value, fail, notes) in [(1, "broken", 1, 1), (2, "broken", 1, 1), (3, "fixed", 0, 2)]
    {
        a.edit(value, &rev.to_string());
        let now = current(s, d, a, rev, fail, notes);
        assert!(!keys.contains(&now["files"][0]["key"]));
        keys.push(now["files"][0]["key"].clone());
    }
    let host = children::pid(&a.snapshot(d, "status")["hostPids"][0]);
    children::host(host, d.pid, &a.node);
    // Retirement runs off the owner thread. Require both quiet and process
    // exit within the same deadline, regardless of which is observed first.
    let quiet = a.until(d, |v| {
        v["observation"]["quiet"].as_bool() == Some(true)
            && !children::process(host).try_exists().unwrap()
    });
    assert_eq!(quiet["files"][0]["current"].as_bool(), Some(false));
    assert_eq!(quiet["observation"]["hosts"], 0);
    assert!(!children::process(host).try_exists().unwrap());
}

fn stale(s: &Scratch, d: &Server, a: &Root, owners: &Path) {
    a.edit("stale", "wake");
    let temp = a.temp(owners);
    let old = a.until(d, |v| {
        v["observation"]["executing"].as_bool() == Some(true) && temp.join("stale").exists()
    });
    assert_eq!(old["observation"]["revision"], 4);
    assert_eq!(old["files"][0]["current"].as_bool(), Some(false));
    let key = old["files"][0]["key"].as_str().unwrap();
    children::host(children::pid(&old["hostPids"][0]), d.pid, &a.node);
    fs::write(temp.join("release-stale"), "").unwrap();
    let newer = current(s, d, a, 5, 1, 3);
    assert_eq!(
        fs::read_to_string(temp.join("old-passed")).unwrap(),
        "stale"
    );
    assert_ne!(newer["files"][0]["key"], key);
    let conn = db(s);
    let id = worktree_id_for(&a.path).unwrap();
    let stale: (i64, i64) = conn
        .query_row(
            "SELECT count(*),count(r.check_id) FROM runs u LEFT JOIN results r ON r.run_id=u.id
         WHERE u.worktree_id=? AND u.revision=4 AND u.end_state='completed'",
            [&id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(stale, (1, 0));
    assert_eq!(
        conn.query_row("SELECT count(*) FROM results WHERE key=?", [key], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap(),
        0
    );
    let transitions = conn
        .prepare("SELECT revision,to_outcome FROM transitions WHERE worktree_id=? ORDER BY id")
        .unwrap()
        .query_map([&id], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(
        transitions,
        vec![(1, "fail".into()), (3, "pass".into()), (5, "fail".into())]
    );
}

#[test]
#[ignore = "requires both Node pins, committed bundle and Linux subreaper"]
fn linked_worktrees_survive_owner_loss() {
    let _exclusive = super::CHILDREN.lock().unwrap();
    let tmp = super::repo();
    let [mut a, mut b] = linked_short_exit(tmp.path());
    let live = a.path.join(".git/squeal");
    sentinels(&live, true);
    let init = invoke(&a.path, "init", &[], "", 0);
    let s = Scratch::open(&a.path).unwrap();
    assert_eq!(init["clone"], s.clone_id());
    let family = Family::new(&s, tmp);
    let d = Server::ensure([&a, &b], &s);
    a.register(&d, false);
    b.register(&d, false);
    assert_ne!(a.reg, b.reg);
    let first = current(&s, &d, &a, 0, 0, 0);
    let peer = current(&s, &d, &b, 0, 0, 0);
    assert_ne!(first["files"][0]["key"], peer["files"][0]["key"]);
    identity(&s, &family, &a);
    identity(&s, &family, &b);
    changes(&s, &d, &a);
    stale(&s, &d, &a, &family.owners);

    a.edit("crash", "busy");
    let temp = a.temp(&family.owners);
    let blocked = a.until(&d, |v| {
        v["observation"]["executing"].as_bool() == Some(true) && temp.join("crash").exists()
    });
    assert_eq!(blocked["observation"]["revision"], 6);
    b.edit("broken", "independent");
    let peer = current(&s, &d, &b, 1, 1, 1);
    let still = a.snapshot(&d, "status");
    assert_eq!(still["observation"]["executing"].as_bool(), Some(true));
    assert_eq!(still["hostPids"], blocked["hostPids"]);
    let busy = children::pid(&still["hostPids"][0]);
    children::host(busy, d.pid, &a.node);
    let worker = children::pid(
        &squeal_json::parse(&fs::read_to_string(temp.join("crash")).unwrap()).unwrap(),
    );
    let proc = children::process(worker);
    assert_eq!(fs::read_link(proc.join("cwd")).unwrap(), a.path);
    assert_eq!(fs::read_link(proc.join("exe")).unwrap(), a.node);
    children::crash(d.pid, busy);
    assert!(!proc.try_exists().unwrap());
    assert!(s.socket().unwrap().exists());
    ServerGuard::acquire(&s).unwrap();
    sentinels(&live, false);

    let old = a.reg.clone();
    a.edit("fixed", "stopped");
    let next = Server::ensure([&b, &a], &s);
    assert_ne!(next.id, d.id);
    assert!(!temp.try_exists().unwrap());
    assert_eq!(
        invoke(&a.path, "shutdown", &[&d.id], "", 1)["error"],
        "Unavailable"
    );
    a.register(&next, false);
    b.register(&next, false);
    let recovered = current(&s, &next, &a, 7, 0, 1);
    identity(&s, &family, &a);
    let restored = b.snapshot(&next, "refresh");
    assert_eq!(restored["files"][0]["current"].as_bool(), Some(true));
    assert_eq!(restored["files"][0]["known"], peer["files"][0]["known"]);
    let peer_old = b.reg.clone();
    b.register(&next, true);
    assert_eq!(
        invoke(
            &b.path,
            "unregister",
            &[&next.id, b.name(), &peer_old],
            "",
            1
        )["error"],
        "Conflict"
    );
    assert_eq!(
        b.snapshot(&next, "refresh")["files"][0]["known"],
        peer["files"][0]["known"]
    );
    invoke(&a.path, "shutdown", &[&next.id], "", 0);
    assert_eq!(children::reap(next.pid).exit_status(), Some(0));
    children::no_children();
    let _guard = ServerGuard::acquire(&s).unwrap();
    assert!(!s.socket().unwrap().try_exists().unwrap() && !family.owners.try_exists().unwrap());
    let conn = db(&s);
    let root_id = worktree_id_for(&a.path).unwrap();
    let interrupted: i64 = conn
        .query_row(
            "SELECT count(*) FROM results WHERE worktree_id=? AND revision=6",
            [&root_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(interrupted, 0);
    for (reg, rev, snap) in [(&old, 0, first), (&a.reg, 7, recovered)] {
        let id = format!("{reg}-1");
        assert_eq!(snap["files"][0]["known"]["runId"], id.as_str());
        let count: i64 = conn
            .query_row(
                "SELECT count(*) FROM runs WHERE worktree_id=? AND id=?
             AND revision=? AND end_state='completed'",
                params![root_id, id, rev],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }
    sentinels(&live, false);
}
