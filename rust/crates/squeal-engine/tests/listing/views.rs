use super::*;
use squeal_keys::{
    files::{ABSENT_LISTING, EMPTY_LISTING, names_hash},
    walk::ViewRead,
};

#[test]
fn completion_rechecks_listing_without_a_notification_and_waits_for_ack() -> io::Result<()> {
    let repo = Repo::new();
    repo.write("src/a.ts", "a");
    fs::create_dir(repo.0.join("src/empty"))?;
    let mut e = repo.start(Ledger::default())?;
    for name in ["./", "src/", "src/empty/", "missing/"] {
        e.listing.name(&mut e.ledger, name)?;
    }
    assert_eq!(e.listing.view(&e.ledger, "missing/"), ViewRead::Unknown);
    e.start()?;
    assert_eq!(e.listing.hash(&e.ledger, "missing/"), Some(ABSENT_LISTING));
    assert_eq!(e.listing.hash(&e.ledger, "src/empty/"), Some(EMPTY_LISTING));
    assert_eq!(e.listing.hash(&e.ledger, "unknown/"), None);
    assert_eq!(e.listing.below(&e.ledger, "src")?, ["src/"]);
    let old = e.listing.view(&e.ledger, "src/empty/");
    repo.write("src/empty/a.ts", "new");
    let pass = e.stage(&hints(&[]), 20)?;
    assert!(pass.revision().changes().is_empty());
    assert_eq!(pass.moved(), ["src/empty/"]);
    assert_eq!(e.listing.view(&e.ledger, "src/empty/"), old);
    e.apply(pass)?;
    assert_eq!(
        e.listing.hash(&e.ledger, "src/empty/"),
        Some(names_hash(&["a.ts"]).as_str())
    );
    assert_eq!(
        e.listing.view(&e.ledger, "src/empty/"),
        ViewRead::Hash("80dLtBOmlJ6fedTUnzbLTrb4v8z3mCOJWwGWwsNXzag=".into())
    );
    let pass = e.stage(&hints(&["src"]), 21)?;
    assert!(pass.moved().contains(&"src/".to_owned()));
    e.apply(pass)?;
    assert_eq!(e.listing.below(&e.ledger, "src")?, ["src/", "src/empty/"]);
    Ok(())
}

#[test]
fn a_kind_change_invalidates_a_walk_even_when_names_match_and_symlinks_decline_proof()
-> io::Result<()> {
    let repo = Repo::new();
    repo.write("data/name", "file");
    let mut e = repo.start(Ledger::default())?;
    for name in ["data/", "data/name/"] {
        e.listing.name(&mut e.ledger, name)?;
    }
    e.start()?;
    let old = e.listing.view(&e.ledger, "data/");
    let hash = e.listing.hash(&e.ledger, "data/").unwrap().to_owned();
    fs::remove_file(repo.0.join("data/name"))?;
    fs::create_dir(repo.0.join("data/name"))?;
    let pass = e.stage(&hints(&[]), 20)?;
    assert_eq!(pass.moved(), ["data/", "data/name/"]);
    e.apply(pass)?;
    assert_ne!(old, e.listing.view(&e.ledger, "data/"));
    assert_eq!(e.listing.hash(&e.ledger, "data/"), Some(hash.as_str()));
    fs::remove_dir(repo.0.join("data/name"))?;
    std::os::unix::fs::symlink("../..", repo.0.join("data/name"))?;
    let pass = e.stage(&hints(&["data"]), 21)?;
    e.apply(pass)?;
    assert_eq!(e.listing.view(&e.ledger, "data/"), ViewRead::Unknown);
    assert_eq!(e.listing.hash(&e.ledger, "data/name/"), None);
    assert!(e.listing.name(&mut e.ledger, "../").is_err());
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn raw_and_replacement_names_are_distinct_for_git_hints_and_views() -> io::Result<()> {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let repo = Repo::new();
    let raw = b"d/\xff";
    let p = Path::new(OsStr::from_bytes(raw));
    repo.write(p, "raw");
    repo.write("d/�", "ignored");
    repo.write(".gitignore", "d/�\n");
    let mut e = repo.start(Ledger::default())?;
    e.listing.name(&mut e.ledger, "d/")?;
    e.start()?;
    assert_eq!(e.hash("d/�"), Content::Unknown);
    assert_eq!(
        e.hash(raw),
        Content::Present(&blob_hash(b"raw", ObjectFormat::Sha1))
    );
    assert_eq!(e.listing.hash(&e.ledger, "d/"), None);
    let old = e.listing.view(&e.ledger, "d/");
    assert!(matches!(old, ViewRead::Hash(_)));
    fs::remove_file(repo.0.join(p))?;
    let pass = e.stage(
        &Batch {
            paths: vec![p.into()],
            ..hints(&[])
        },
        100,
    )?;
    assert_eq!(pass.revision().changes().len(), 1);
    e.apply(pass)?;
    assert_eq!(e.hash(raw), Content::Absent);
    assert_ne!(e.listing.view(&e.ledger, "d/"), old);
    assert_eq!(
        e.listing.hash(&e.ledger, "d/"),
        Some(names_hash(&["�"]).as_str())
    );
    Ok(())
}

#[test]
fn ignored_entries_and_replacements_move_a_settled_parent_without_hints() -> io::Result<()> {
    use std::time::{SystemTime, UNIX_EPOCH};
    let repo = Repo::new();
    repo.write(".gitignore", "*.ignored\n");
    repo.write("src/d/input", "tracked");
    let mut e = repo.start(Ledger::default())?;
    e.listing.name(&mut e.ledger, "src/d/")?;
    let dir = repo.0.join("src/d");
    // Settle the initial observation. Changes after the first add can land
    // in the same clock tick and must still be read.
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let mut check = |names: &[&str], changed: bool| -> io::Result<()> {
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let pass = e
            .listing
            .stage(&mut e.ledger, &mut e.watch, &full(), 1, at)?;
        if changed {
            assert!(
                pass.moved().iter().any(|d| d == "src/d/"),
                "missed directory change: {names:?}"
            );
        }
        e.apply(pass)?;
        assert_eq!(
            e.listing.hash(&e.ledger, "src/d/"),
            Some(names_hash(names).as_str())
        );
        Ok(())
    };
    check(&["input"], false)?;
    repo.write("src/d/a.ignored", "new");
    check(&["a.ignored", "input"], true)?;
    fs::rename(dir.join("a.ignored"), dir.join("b.ignored"))?;
    check(&["b.ignored", "input"], true)?;
    fs::remove_file(dir.join("b.ignored"))?;
    check(&["input"], true)?;
    fs::rename(&dir, repo.0.join("old"))?;
    repo.write("src/d/input", "tracked");
    check(&["input"], true)?;
    Ok(())
}
