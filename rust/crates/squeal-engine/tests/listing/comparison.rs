use super::*;
use squeal_engine::revision::{Disk, Source};
use std::os::unix::fs::{PermissionsExt, symlink};

#[test]
fn reject_ancestor_replacement_between_inspection_and_staging() -> io::Result<()> {
    for (label, swap) in [
        ("rename", "mv src old; mkdir src; mv old/sub src/sub"),
        ("link", "mv src old; ln -s old src"),
        ("nested", "mkdir src/.git"),
    ] {
        let repo = Repo::new_named(label);
        repo.write("src/sub/one", "one");
        repo.write("src/sub/two", "two");
        if label == "nested" {
            // Evict src's descriptors before the swap; closed groups must
            // still reject a late checkout marker.
            for i in 0..130 {
                repo.write(format!("wide/{i}/item"), "file");
            }
        }
        repo.git(&["add", "."]);
        // Force a deterministic race at the ignore check. Even the leaf inodes
        // and bytes survive these replacements.
        repo.write(".git/wrapped", &format!("#!/bin/sh\nset -e\nif [ \"$1\" = check-ignore ]; then {swap}; fi\nexec /usr/bin/git \"$@\"\n"));
        let git = repo.0.join(".git/wrapped");
        fs::set_permissions(&git, fs::Permissions::from_mode(0o700))?;
        let env = WorktreeEnv::new(
            repo.0.clone(),
            repo.0.clone(),
            repo.0.clone(),
            git,
            None,
            [("GIT_NO_REPLACE_OBJECTS".into(), "1".into())].into(),
        )?;
        let mut e = repo.start(Ledger::default())?;
        e.listing = Listing::new(&env, Duration::from_secs(5))?;
        let extra = e.ledger.intern(b"missing")?;
        e.listing.set_extras(&[extra]);
        let error = e
            .stage(&full(), 0)
            .err()
            .expect("accepted a swapped ancestor");
        assert_eq!(error.kind(), io::ErrorKind::WouldBlock, "{label}: {error}");
        assert_eq!(e.ledger.epoch(), 0);
    }
    Ok(())
}

#[test]
fn inspected_files_match_disk_and_scope_boundaries_stay_opaque() -> io::Result<()> {
    let repo = Repo::new();
    repo.write("src/sub/file", "abc");
    fs::hard_link(repo.0.join("src/sub/file"), repo.0.join("src/sub/alias"))?;
    symlink("../target", repo.0.join("src/sub/link"))?;
    symlink("sub", repo.0.join("src/parent"))?;
    repo.write("src/nested/.git", "");
    repo.write("src/nested/item", "hidden");
    #[cfg(target_os = "linux")]
    rustix::fs::mkfifoat(
        rustix::fs::CWD,
        repo.0.join("src/sub/fifo"),
        rustix::fs::Mode::RUSR,
    )?;
    repo.write(".gitignore", "src/nested/\n");
    let mut e = repo.start(Ledger::default())?;
    let ordinary = [
        "src/sub/file",
        "src/sub/alias",
        "src/sub/link",
        "src/sub/fifo",
        "src/sub/missing",
        "src/sub",
        "src/sub/file/child",
    ];
    let opaque = ["src/parent/file", "src/nested/item"];
    let extras = ordinary
        .iter()
        .chain(&opaque)
        .map(|name| e.ledger.intern(name.as_bytes()))
        .collect::<io::Result<Vec<_>>>()?;
    e.listing.set_extras(&extras);
    e.start()?;
    let mut disk = Disk::new(&repo.0, ObjectFormat::Sha1, || 1234)?;
    for name in ordinary {
        let id = e.ledger.paths().lookup(name.as_bytes()).unwrap();
        assert_eq!(
            e.ledger.record(id).map(|r| r.stat),
            disk.stat(name.as_bytes())?,
            "{name}"
        );
        let hash = disk.hash(name.as_bytes())?;
        assert_eq!(
            e.hash(name),
            hash.as_deref().map_or(Content::Absent, Content::Present),
            "{name}"
        );
    }
    assert_eq!(
        e.hash("src/sub/link"),
        Content::Present(&blob_hash(b"../target", ObjectFormat::Sha1))
    );
    for name in opaque {
        assert_eq!(e.hash(name), Content::Unknown);
    }
    assert_eq!(e.listing.watch_spec(&e.ledger)?.hard_links.len(), 2);
    Ok(())
}

#[test]
fn accepted_ids_are_local_to_the_ledger_and_extras_registration() -> io::Result<()> {
    let repo = Repo::new();
    repo.write("tracked", "a");
    repo.git(&["add", "."]);
    let mut e = repo.start(Ledger::default())?;
    e.start()?;
    e.ledger = Ledger::default();
    let other = e.ledger.intern(b"not-tracked")?;
    let pass = e.stage(&full(), 1)?;
    e.apply(pass)?;
    assert_eq!(e.ledger.hash(other), Content::Unknown);
    assert!(matches!(e.hash("tracked"), Content::Present(_)));
    e.listing.set_extras(&[other]);
    let pass = e.stage(&hints(&[]), 2)?;
    e.apply(pass)?;
    assert_eq!(e.ledger.hash(other), Content::Absent);
    Ok(())
}

#[test]
fn restored_mtime_and_matching_restart_stat_cannot_hide_new_bytes() -> io::Result<()> {
    let repo = Repo::new();
    repo.write("src/file", "abc");
    let path = repo.0.join("src/file");
    let old = std::time::UNIX_EPOCH + Duration::from_secs(1);
    fs::File::open(&path)?.set_modified(old)?;
    let mut e = repo.start(Ledger::default())?;
    let pass = e
        .listing
        .stage(&mut e.ledger, &mut e.watch, &full(), 0, 3000)?;
    e.apply(pass)?;
    let id = e.ledger.paths().lookup(b"src/file").unwrap();
    let original = e.ledger.record(id).unwrap().clone();
    // Change the inode too, so this is deterministic even on coarse clocks.
    repo.write("swap", "xyz");
    fs::File::open(repo.0.join("swap"))?.set_modified(old)?;
    fs::rename(repo.0.join("swap"), &path)?;
    let pass = e.stage(&full(), 1)?;
    assert_eq!(pass.revision().changes().len(), 1);
    e.apply(pass)?;
    let mut restored = e.ledger.record(id).unwrap().clone();
    assert_eq!(restored.stat.mtime_ms, original.stat.mtime_ms);
    restored.hash = original.hash;
    e.ledger = Ledger::restore(7, [(b"src/file", restored)])?;
    let pass = e.stage(&full(), 2)?;
    assert_eq!(pass.revision().number(), Some(8));
    e.apply(pass)?;
    assert_eq!(
        e.hash("src/file"),
        Content::Present(&blob_hash(b"xyz", ObjectFormat::Sha1))
    );
    Ok(())
}
