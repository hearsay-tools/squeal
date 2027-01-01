//! The names of the worktree itself. A look that failed has changed nothing, so
//! what the watch told it is told to the next one.
use super::*;

/// The tests that list the worktree have seen its names. Then a look for an edit
/// below it is disturbed by `meanwhile`. What the repeat says of those names.
fn after(name: &str, before: &str, meanwhile: &[&str], whole: bool) -> io::Result<bool> {
    let mut tree = Tree::new(name)?;
    let root = tree.dir.join("repo");
    sh(&root, "touch a/new");
    std::thread::sleep(Duration::from_millis(12));
    tree.follow();
    tree.check("the start");
    tree.listing.name_top();
    let old = tree.listing.top().clone();
    // Git is asked about a file that is gone, and then does the next of `meanwhile`.
    sh(&root, &format!("{before}\nrm a/new"));
    for (n, change) in meanwhile.iter().enumerate() {
        let script = format!("sleep 0.012\n{change}\ntouch a/{n}\nsleep 0.012\n");
        fs::write(tree.dir.join(format!("meanwhile/{n}")), script)?;
    }
    if whole {
        tree.watch.request_reconcile();
    }
    std::thread::sleep(Duration::from_millis(12));
    let failed = tree.failed;
    tree.follow();
    assert!(tree.failed > failed, "no look failed");
    let now = tree.listing.top();
    assert_eq!(now.names, old.names);
    Ok(now.moved != old.moved)
}

#[test]
fn a_look_that_failed_does_not_move_the_names_of_the_worktree() -> io::Result<()> {
    assert!(!after("below", "", &[""], false)?);
    assert!(!after("below-twice", "", &["", ""], false)?);
    assert!(!after("below-whole", "", &["", ""], true)?);
    // Tools make and remove what git ignores there all the time.
    let tool = "touch x.tmp; rm x.tmp";
    assert!(!after("ignored", tool, &[tool, ""], false)?);
    Ok(())
}

#[test]
fn what_came_and_went_there_before_or_during_it_is_told() -> io::Result<()> {
    let (came, back) = ("touch x; rm x", "mv e aside; mv aside e");
    for (n, change) in [came, back].into_iter().enumerate() {
        for whole in [false, true] {
            let name = |when: &str| format!("{when}-{n}-{whole}");
            assert!(after(&name("before"), change, &["", ""], whole)?);
            assert!(after(&name("during"), "", &[change, ""], whole)?);
            assert!(after(&name("between"), "", &["", change], whole)?);
        }
    }
    Ok(())
}

/// The failed look was told of `first`. What the next one says after `later`. An
/// ignored name of its own explains the folder's time, so the time tells nothing.
fn told_twice(name: &str, first: &str, later: &str) -> io::Result<bool> {
    let mut tree = Tree::new(&format!("twice-{name}"))?;
    let root = tree.dir.join("repo");
    tree.check("the start");
    let old = tree.listing.top().moved;
    // Git is asked about this name alone, after the watch has told it.
    sh(&root, &format!("printf 1234 > a/file; {first}"));
    let meanwhile = tree.dir.join("meanwhile");
    for n in 0..20 {
        let script = format!("sleep 0.012; touch a/{n}");
        fs::write(meanwhile.join(n.to_string()), script)?;
    }
    std::thread::sleep(Duration::from_millis(12));
    // A batch has only so many of the events that wait.
    let hints = (0..1_000).find_map(|_| tree.hints()).unwrap();
    let mut look = |hints: &Hints| {
        let (ledger, watch) = (&mut tree.ledger, &mut tree.watch);
        (tree.listing).stage_attached(ledger, watch, hints, tree.now, wall())
    };
    let failed = look(&hints).err().map(|e| e.kind());
    assert_eq!(failed, Some(io::ErrorKind::WouldBlock));
    fs::remove_dir_all(&meanwhile)?;
    sh(
        &root,
        &format!("{later}; touch y.tmp; rm y.tmp; sleep 0.012"),
    );
    drop(look(&hints)?);
    Ok(tree.listing.top().moved != old)
}

#[test]
fn the_next_look_has_what_the_failed_one_was_told_and_the_newer() -> io::Result<()> {
    // Git ignores `f.dir` as a folder, and not as a file.
    let (file, folder) = ("touch f.dir; rm f.dir", "mkdir f.dir; rmdir f.dir");
    let back = "mv e aside; mv aside e";
    for (name, first, later, moved) in [
        ("only-first", "touch x; rm x", ":", true),
        ("ignored", "touch x.tmp; rm x.tmp", ":", false),
        ("folder-again", folder, folder, false),
        ("folder-then-file", folder, file, true),
        ("file-then-folder", file, folder, true),
        ("back-again", back, back, true),
    ] {
        assert_eq!(told_twice(name, first, later)?, moved, "{name}");
    }
    Ok(())
}

/// So many names, all ignored, that the watch may have lost one.
#[test]
fn too_many_names_before_or_after_a_failed_look_count_as_moved() -> io::Result<()> {
    let names = "seq 1 9000 | sed 's/$/.tmp/' | xargs";
    let many = format!("{names} touch; {names} rm");
    let few = "touch x.tmp; rm x.tmp";
    assert!(told_twice("many-first", &many, few)?);
    assert!(told_twice("many-later", few, &many)?);
    Ok(())
}
