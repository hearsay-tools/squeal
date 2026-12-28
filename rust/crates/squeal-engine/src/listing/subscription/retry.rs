//! 032-1100: Git checks a vanished name after the look took the root events
//! but before it verifies the folders. Disturb the look at that exact point.
use super::*;
use std::{fs, process::Command};

struct Tree(PathBuf);
impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn fixture(name: &str) -> io::Result<(Tree, Listing, Ledger, Watch)> {
    let tmp = std::env::temp_dir().join(format!("squeal-retry-{}-{name}", std::process::id()));
    fs::create_dir(&tmp)?;
    let tree = Tree(tmp.clone());
    let root = tmp.join("root");
    assert!(
        Command::new("/usr/bin/git")
            .env_clear()
            .args(["init", "-q"])
            .arg(&root)
            .status()?
            .success()
    );
    fs::create_dir(root.join("sub"))?;
    fs::write(root.join("sub/file"), "first")?;
    fs::write(root.join("sub/other"), "second")?;
    fs::write(root.join(".gitignore"), "*.tmp\n")?;
    assert!(
        Command::new("/usr/bin/git")
            .env_clear()
            .current_dir(&root)
            .args(["add", "."])
            .status()?
            .success()
    );
    let git = tmp.join("git");
    let script = r#"#!/bin/sh
if [ "$1" = check-ignore ] && [ -f ../during ]; then
    read -r name < ../during
    : > "$name"; /bin/rm "$name"
    /bin/mkdir sub/fixture; /bin/rmdir sub/fixture
fi
exec /usr/bin/git "$@"
"#;
    // Write in a child so a concurrent fork cannot inherit a writable
    // descriptor for the executable (ETXTBSY).
    assert!(
        Command::new("/bin/sh")
            .args([
                "-c",
                r#"printf '%s' "$1" > "$2" && chmod 755 "$2""#,
                "sh",
                script
            ])
            .arg(&git)
            .status()?
            .success()
    );
    let env = WorktreeEnv::new(
        root.clone(),
        tmp.clone(),
        tmp,
        git,
        None,
        [("GIT_NO_REPLACE_OBJECTS".into(), "1".into())].into(),
    )?;
    let mut ledger = Ledger::default();
    let mut listing = Listing::new(&env, Duration::from_secs(5))?;
    let mut watch = Watch::start(&root, listing.watch_spec(&ledger)?, 0)?;
    let full = watch.drain(0).unwrap();
    let initial = listing.stage_attached(&mut ledger, &mut watch, &full, 0, 0)?;
    listing.accept(&mut ledger, initial)?;
    listing.name_top();
    let _ = watch.drain(0);
    Ok((tree, listing, ledger, watch))
}

fn hint() -> Hints {
    Hints {
        paths: vec!["sub/file".into()],
        reconcile: false,
        lost: None,
    }
}

#[test]
fn two_failed_looks_keep_the_first_and_intervening_entries() -> io::Result<()> {
    let (tree, mut listing, mut ledger, mut watch) = fixture("twice")?;
    let before = tree.0.join("root/before");
    fs::write(&before, "")?;
    fs::remove_file(before)?;
    for name in ["during", "later"] {
        fs::write(tree.0.join("during"), name)?;
        let error = listing
            .stage_attached(&mut ledger, &mut watch, &hint(), 1, 1)
            .err()
            .unwrap();
        assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
    }
    let came = watch.entries();
    assert!(!came.lost && !came.more, "{came:?}");
    let names = came.names.keys().map(|n| n.as_path()).collect::<Vec<_>>();
    assert_eq!(
        names,
        [Path::new("before"), Path::new("during"), Path::new("later")]
    );
    fs::remove_file(tree.0.join("during"))?;
    watch.restore_entries(came);
    let pass = listing.stage_attached(&mut ledger, &mut watch, &hint(), 2, 2)?;
    assert!(pass.top_moved);
    Ok(())
}

#[test]
fn a_disturbed_folder_does_not_move_the_root_or_replace_the_watch() -> io::Result<()> {
    let (tree, mut listing, mut ledger, mut watch) = fixture("folder")?;
    let before = tree.0.join("root/before.tmp");
    fs::write(&before, "")?;
    fs::remove_file(before)?;
    fs::write(tree.0.join("during"), "during.tmp")?;
    let error = listing
        .stage_attached(&mut ledger, &mut watch, &hint(), 1, 1)
        .err()
        .unwrap();
    assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
    fs::remove_file(tree.0.join("during"))?;
    assert!(listing.synced.is_some());
    let mut batch = hint();
    Listing::retry(&mut batch, &error);
    assert!(!batch.reconcile && batch.paths.contains(&PathBuf::from("sub")));
    assert!(watch.drain(1).is_none());
    let mut full = Hints {
        reconcile: true,
        ..hint()
    };
    Listing::retry(&mut full, &error);
    assert!(full.reconcile);
    let pass = listing.stage_attached(&mut ledger, &mut watch, &batch, 2, 2)?;
    assert!(!pass.top_moved);
    assert!(pass.revision().number().is_none());
    Ok(())
}

#[test]
fn a_timeout_before_entries_keeps_the_watch_and_does_not_invent_loss() -> io::Result<()> {
    let (_tree, mut listing, mut ledger, mut watch) = fixture("timeout")?;
    let stamp = listing.top().clone();
    listing.set_deadline(Some(std::time::Instant::now()));
    let error = listing
        .stage_attached(&mut ledger, &mut watch, &hint(), 1, 1)
        .err()
        .unwrap();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert!(listing.synced.is_some() && listing.names.is_none());
    listing.set_deadline(None);
    let pass = listing.stage_attached(&mut ledger, &mut watch, &hint(), 2, 2)?;
    assert!(!pass.top_moved);
    assert_eq!(listing.top(), &stamp);
    Ok(())
}

#[test]
fn replacing_a_folder_is_not_a_narrow_retry() -> io::Result<()> {
    let (tree, listing, _, _) = fixture("replaced")?;
    let root = Root::open(listing.root())?;
    let mut walk = inspect::Walk::default();
    walk.inspect(&root, Path::new("sub/file"))?;
    let dir = tree.0.join("root/sub");
    fs::rename(&dir, tree.0.join("old"))?;
    fs::create_dir(dir)?;
    let error = walk.verify(split::Threads::new(1), &root).unwrap_err();
    let mut batch = hint();
    Listing::retry(&mut batch, &error);
    assert!(batch.reconcile);
    Ok(())
}

#[test]
fn a_changed_ignore_or_index_widens_a_folder_retry() -> io::Result<()> {
    for what in ["index", "ignore"] {
        let (tree, mut listing, mut ledger, mut watch) = fixture(what)?;
        let root = tree.0.join("root");
        fs::write(root.join("before.tmp"), "not listed")?;
        fs::write(tree.0.join("during"), "during.tmp")?;
        let error = listing
            .stage_attached(&mut ledger, &mut watch, &hint(), 1, 1)
            .err()
            .unwrap();
        fs::remove_file(tree.0.join("during"))?;
        let mut batch = hint();
        Listing::retry(&mut batch, &error);
        assert!(!batch.reconcile);
        if what == "index" {
            assert!(
                Command::new("/usr/bin/git")
                    .env_clear()
                    .current_dir(&root)
                    .args(["add", "-f", "before.tmp"])
                    .status()?
                    .success()
            );
        } else {
            fs::write(root.join(".gitignore"), "")?;
        }
        // No new hints supplied. The file is outside the disturbed subtree.
        let pass = listing.stage_attached(&mut ledger, &mut watch, &batch, 2, 2)?;
        listing.accept(&mut ledger, pass)?;
        let id = ledger.paths().lookup(b"before.tmp").unwrap();
        assert!(ledger.record(id).is_some());
    }
    Ok(())
}
