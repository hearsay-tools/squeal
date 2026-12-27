use super::*;
use std::io::ErrorKind;

fn refused(owner: &Owner<'_>) {
    let attempt = owner.fresh(Instant::now() + Duration::from_secs(2));
    assert_eq!(attempt.map(drop).unwrap_err().kind(), ErrorKind::WouldBlock);
}

#[test]
#[ignore = "requires paired Node executables"]
fn changed_settled_input_blocks_acquisition_and_confirmation() {
    let repo = mixed();
    let h = start(&repo);
    let owner = owner(&repo, &h);
    let pin = consumer(&repo);
    let cut = owner.fresh(end()).unwrap();
    let guard = project(&owner, &pin, &cut);
    let path = repo.root.join("red.test.mjs");
    let original = fs::read_to_string(&path).unwrap();
    let mtime = path.metadata().unwrap().modified().unwrap();
    fs::write(&path, original.replace("fail", "oops")).unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(mtime)
        .unwrap();
    refused(&owner);
    assert_eq!(
        guard.recheck(&owner).unwrap_err().kind(),
        ErrorKind::WouldBlock
    );
    wait(|| !repo.read(|tx| guard.revalidate(tx)));
    fs::write(h.temp().join("go"), "").unwrap();
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn ignored_listing_withdrawal_refuses_even_after_revert() {
    let repo = mixed();
    fs::write(repo.root.join(".gitignore"), "node_modules/\nother/*\n").unwrap();
    let dir = repo.root.join("other");
    fs::create_dir(&dir).unwrap();
    write(&repo, |tx, _| {
        tx.execute(
            "INSERT INTO meta(key,value) VALUES ('observed.app',?)",
            [r#"{"red.test.mjs":["other/"]}"#],
        )
    });
    let h = start(&repo);
    let owner = owner(&repo, &h);
    let pin = consumer(&repo);
    let cut = owner.fresh(end()).unwrap();
    let guard = project(&owner, &pin, &cut);
    fs::write(dir.join("entry"), "new").unwrap();
    refused(&owner);
    wait(|| !repo.read(|tx| guard.revalidate(tx)));
    fs::remove_file(dir.join("entry")).unwrap();
    refused(&owner);
    assert!(guard.recheck(&owner).is_err());
    fs::write(h.temp().join("go"), "").unwrap();
    wait(|| !h.last().unwrap().running);
    let restored = crate::late::beside_edit(|| owner.fresh(end()));
    assert_eq!(restored.evidence().revision, cut.evidence().revision);
    assert_eq!(
        restored.evidence().files[0].key,
        cut.evidence().files[0].key
    );
    assert!(restored.evidence().withdrawals > cut.evidence().withdrawals);
    assert!(guard.recheck(&owner).is_err());
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn ledger_replacement_at_equal_revision_refuses_the_original_cut() {
    let repo = mixed();
    let h = start(&repo);
    let owner = owner(&repo, &h);
    let pin = consumer(&repo);
    let cut = owner.fresh(end()).unwrap();
    let guard = project(&owner, &pin, &cut);
    // Fault between acquisition and a later projection. No key, growth or result change.
    assert_eq!(
        write(&repo, |tx, id| {
            tx.execute(
                "UPDATE meta SET value=lower(hex(randomblob(16)))||substr(value,33)
                 WHERE key='dev.ledger.'||?||'.stamp'",
                [id],
            )
        }),
        1
    );
    assert!(!repo.read(|tx| guard.revalidate(tx)));
    assert!(guard.recheck(&owner).is_err());
    assert!(cut.project(&pin, 200, None, live(), |_, _| Ok(())).is_err());
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_growth_during_disk_check_refuses_before_reply() {
    use squeal_scheduler::capacity::Capacity;
    use std::os::unix::fs::PermissionsExt;
    let repo = mixed();
    let peer = repo.linked();
    fs::write(
        peer.join("x.test.mjs"),
        r#"import test from 'node:test';
        import path from 'node:path';
        test('loads', async () => {
          const name = path.basename(process.cwd());
          await import('./' + name + '.mjs');
        });"#,
    )
    .unwrap();
    let pool = daemon::registration::Owners::new(
        repo.scratch.clone(),
        repo.writer.clone(),
        Capacity::new(2.try_into().unwrap(), 2.try_into().unwrap()),
        temp(&repo),
        Duration::from_secs(30),
    )
    .unwrap();
    let mut s = settings(&repo.root);
    s.git = s.home.join("git");
    fs::write(
        &s.git,
        r#"#!/bin/sh
umask 077
if [ -e "$0.block" ]; then
    : > "$0.started"
    while [ -e "$0.block" ]; do /bin/sleep 0.01; done
fi
exec /usr/bin/git "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
    let h = pool.start(s.clone()).unwrap();
    run(&h);
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    let pin = consumer(&repo);
    let cut = owner.fresh(end()).unwrap();
    let guard = project(&owner, &pin, &cut);
    let b = pool.start(settings(&peer)).unwrap();
    b.evidence(end()).unwrap();
    assert!(h.confirm(cut.evidence(), end()).unwrap());
    // Force growth after sync_shared and before sampling the growth stamp.
    // No owner step can notice the withdrawal before the final forced check.
    let gate = s.home.join("git.block");
    fs::write(&gate, "").unwrap();
    std::thread::scope(|scope| {
        let comparing = scope.spawn(|| owner.fresh(end()).map(drop));
        wait(|| s.home.join("git.started").exists() || comparing.is_finished());
        assert!(!comparing.is_finished());
        b.request(vec![TestFileRef::new("app", "x.test.mjs")], 5000, end())
            .unwrap();
        wait(|| repo.read(daemon::inventory::stamp) > cut.evidence().growth.unwrap());
        assert!(!repo.read(|tx| guard.revalidate(tx)));
        fs::remove_file(gate).unwrap();
        assert_eq!(
            comparing.join().unwrap().unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
    });
    assert!(guard.recheck(&owner).is_err());
    assert!(h.last().unwrap().executing);
    fs::write(h.temp().join("go"), "").unwrap();
    b.retire(end()).unwrap();
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn changed_install_without_revision_blocks_fresh_cut() {
    let repo = mixed();
    fs::write(repo.root.join(".gitignore"), "node_modules/\npatches/\n").unwrap();
    fs::write(
        repo.root.join("node_modules/.package-lock.json"),
        r#"{"lockfileVersion":3,"packages":{}}"#,
    )
    .unwrap();
    fs::create_dir(repo.root.join("patches")).unwrap();
    let h = start(&repo);
    let owner = owner(&repo, &h);
    let pin = consumer(&repo);
    let cut = owner.fresh(end()).unwrap();
    let guard = project(&owner, &pin, &cut);
    fs::write(repo.root.join("patches/new.patch"), "changed").unwrap();
    refused(&owner);
    wait(|| !repo.read(|tx| guard.revalidate(tx)));
    assert!(guard.recheck(&owner).is_err());
    assert_eq!(h.last().unwrap().revision, cut.evidence().revision);
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn already_refining_is_not_a_stable_publication() {
    let repo = mixed();
    let h = start(&repo);
    let owner = owner(&repo, &h);
    assert!(matches!(owner.fresh(Instant::now()), Err(e) if e.kind() == ErrorKind::TimedOut));
    std::thread::scope(|scope| {
        let refresh = scope.spawn(|| h.evidence(end()).map(drop));
        wait(|| owner.inspect(end()).unwrap().refining);
        refused(&owner);
        assert!(!refresh.is_finished());
        fs::write(h.temp().join("go"), "").unwrap();
        refresh.join().unwrap().unwrap();
    });
    h.retire(end()).unwrap();
}
