use super::*;
use squeal_engine::revision::{Disk, Source};
use std::os::unix::fs::{PermissionsExt, symlink};

fn with_ignore(repo: &Repo, action: &str) -> io::Result<Engine> {
    let script = format!(
        r#"#!/bin/sh
set -e
if [ "$1" = check-ignore ]; then {action}; fi
exec /usr/bin/git "$@"
"#,
    );
    repo.write(".git/wrapped", &script);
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
    Ok(e)
}

#[test]
fn reject_ancestor_replacement_between_inspection_and_staging() -> io::Result<()> {
    for (label, threads, swap) in [
        ("rename", 1, "mv src old; mkdir src; mv old/sub src/sub"),
        ("link", 1, "mv src old; ln -s old src"),
        ("nested", 1, "mkdir src/.git"),
        (
            "rename-split",
            4,
            "mv src old; mkdir src; mv old/sub src/sub",
        ),
        ("link-split", 4, "mv src old; ln -s old src"),
        ("nested-split", 4, "mkdir src/.git"),
    ] {
        let repo = Repo::new_named(label);
        // Enough for a look on several threads.
        if threads > 1 {
            for i in 0..2_500 {
                repo.write(format!("many/{}/{i}", i % 50), "file");
            }
        }
        repo.write("src/sub/one", "one");
        repo.write("src/sub/two", "two");
        if label.starts_with("nested") {
            // Evict src's descriptors before the swap; closed groups must
            // still reject a late checkout marker.
            for i in 0..130 {
                repo.write(format!("wide/{i}/item"), "file");
            }
        }
        repo.git(&["add", "."]);
        // Force a deterministic race at the ignore check. Even the leaf inodes
        // and bytes survive these replacements.
        let mut e = with_ignore(&repo, swap)?;
        e.listing.set_threads(threads);
        let error = e
            .stage(&full(), 0)
            .err()
            .expect("accepted a swapped ancestor");
        assert_eq!(error.kind(), io::ErrorKind::WouldBlock, "{label}: {error}");
        assert_eq!(e.ledger.epoch(), 0);
    }
    Ok(())
}

/// A look after the time in which a file counts as just written, and is read.
#[cfg(target_os = "linux")]
fn look_later(e: &mut Engine) -> io::Result<()> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let at = i64::try_from(now.unwrap().as_millis()).unwrap() + 3_000;
    let pass = (e.listing).stage(&mut e.ledger, &mut e.watch, &full(), 0, at)?;
    assert_eq!(pass.revision().changes().len(), 0);
    e.apply(pass)
}

/// Opens of `src` during one look that finds nothing.
#[cfg(target_os = "linux")]
fn opens(repo: &Repo, e: &mut Engine) -> io::Result<usize> {
    use rustix::fs::inotify;
    let fd = inotify::init(inotify::CreateFlags::NONBLOCK)?;
    // The same event twice in a row counts once, so also ask for what is between.
    let each = inotify::WatchFlags::OPEN | inotify::WatchFlags::CLOSE_NOWRITE;
    inotify::add_watch(&fd, repo.0.join("src"), each)?;
    look_later(e)?;
    let mut buf = [std::mem::MaybeUninit::uninit(); 4096];
    let mut read = inotify::Reader::new(&fd, &mut buf);
    let mut count = 0;
    while let Ok(event) = read.next() {
        let opened = event.events().contains(inotify::ReadFlags::OPEN);
        count += usize::from(opened && event.file_name().is_none());
    }
    Ok(count)
}

/// 032-1326. The files are known, so no folder is opened to ask git.
#[test]
#[cfg(target_os = "linux")]
fn the_watch_saves_a_visit_of_each_folder_before_git() -> io::Result<()> {
    // Another test here that starts a program holds the folder open for a moment.
    low_fd(|| {
        let repo = Repo::new();
        repo.write("src/one", "one");
        repo.git(&["add", "."]);
        let mut e = with_ignore(&repo, ":")?;
        // Two that open it at once would count as one.
        repo.write(
            ".git/wrapped",
            "#!/bin/sh\nexec flock \"$0\" /usr/bin/git \"$@\"\n",
        );
        e.start()?;
        look_later(&mut e)?;
        let told = opens(&repo, &mut e)?;
        e.watch = Watch::commit(&repo.0, e.listing.watch_spec(&e.ledger)?, 0)?;
        assert_eq!(opens(&repo, &mut e)?, told + 1);
        Ok(())
    })
}

#[test]
fn a_swap_while_git_answers_is_found_with_and_without_the_watch() -> io::Result<()> {
    for (label, swap) in [
        ("rename", "mv src old; mkdir src; mv old/sub src/sub"),
        ("link", "mv src old; ln -s old src"),
        ("back", "mv src old; mv old src"),
        ("inner", "mv src/sub old; mkdir src/sub; mv old/* src/sub"),
        ("nested", "mkdir src/sub/.git"),
        ("nested-file", "echo > src/.git"),
        ("new", "echo > src/sub/new"),
        ("gone", "rm src/sub/two"),
        ("nothing", ":"),
        ("edit", "echo more >> src/sub/one"),
        ("elsewhere", "mkdir -p none/made; echo > none/made/file"),
    ] {
        for watched in [true, false] {
            let repo = Repo::new_named(&format!("{label}-{watched}"));
            repo.write("src/sub/one", "one");
            repo.write("src/sub/two", "two");
            repo.write("none/made/one", "1");
            repo.write(".gitignore", "made\n");
            repo.git(&["add", "."]);
            let mut e = with_ignore(
                &repo,
                &format!("if [ -f .git/now ]; then rm .git/now; {swap}; fi"),
            )?;
            e.start()?;
            if !watched {
                e.watch = Watch::commit(&repo.0, e.listing.watch_spec(&e.ledger)?, 0)?;
            }
            repo.write(".git/now", "");
            let done = e.stage(&full(), 1).map(|_| ());
            assert!(!repo.0.join(".git/now").exists(), "{label}");
            let kept = matches!(label, "nothing" | "edit" | "elsewhere");
            let kind = done.as_ref().map_err(io::Error::kind);
            let wanted = if kept {
                Ok(&())
            } else {
                Err(io::ErrorKind::WouldBlock)
            };
            assert_eq!(kind, wanted, "{label} {watched}: {done:?}");
            // The next one is about what is there now.
            let batch = e.watch.drain(1_000).unwrap_or(full());
            let next = e.stage(
                &Batch {
                    reconcile: true,
                    ..batch
                },
                1_000,
            )?;
            e.apply(next)?;
            let there = fs::read(repo.0.join("src/sub/one"))?;
            let seen =
                e.hash("src/sub/one") == Content::Present(&blob_hash(&there, ObjectFormat::Sha1));
            assert_eq!(
                seen,
                !matches!(label, "link" | "nested" | "nested-file"),
                "{label} {watched}"
            );
        }
    }
    Ok(())
}

/// 032-1326 with 032-1321. Another mode of a folder is no move, so the watch does
/// not refuse the look. But nobody reads in a closed folder: what the look finds
/// is right before or after that moment, and the next one has what is there.
#[test]
fn a_folder_that_closes_or_opens_while_git_answers_is_known_with_the_next_look() -> io::Result<()> {
    let mode = |repo: &Repo, mode| {
        fs::set_permissions(repo.0.join("src/sub"), fs::Permissions::from_mode(mode)).unwrap();
    };
    for (label, shut, swap) in [
        ("closes", false, "chmod 0 src/sub"),
        ("opens", true, "chmod 755 src/sub"),
        ("shortly", false, "chmod 0 src/sub; chmod 755 src/sub"),
        ("stays", true, ":"),
        ("edited", true, "chmod 755 src/sub; echo more > src/sub/one"),
    ] {
        for watched in [true, false] {
            let repo = Repo::new_named(&format!("mode-{label}-{watched}"));
            repo.write("src/sub/one", "one");
            repo.git(&["add", "."]);
            let action = format!("if [ -f .git/now ]; then rm .git/now; {swap}; fi");
            let mut e = with_ignore(&repo, &action)?;
            e.start()?;
            if shut {
                mode(&repo, 0);
                let pass = e.stage(&full(), 1)?;
                e.apply(pass)?;
                assert_eq!(e.hash("src/sub/one"), Content::Absent, "{label}");
            }
            if !watched {
                e.watch = Watch::commit(&repo.0, e.listing.watch_spec(&e.ledger)?, 0)?;
            }
            repo.write(".git/now", "");
            match e.stage(&full(), 1) {
                Ok(pass) => e.apply(pass)?,
                Err(why) => assert_eq!(why.kind(), io::ErrorKind::WouldBlock, "{label}: {why}"),
            }
            assert!(!repo.0.join(".git/now").exists(), "{label}");
            let batch = e.watch.drain(1_000);
            if watched && label != "stays" {
                let told = batch.as_ref().map(|b| b.paths.clone()).unwrap_or_default();
                let sub = Path::new("src/sub");
                assert!(told.iter().any(|p| sub.starts_with(p)), "{label} {told:?}");
            }
            let pass = e.stage(&full(), 1_000)?;
            e.apply(pass)?;
            let seen = e.hash("src/sub/one");
            match fs::read(repo.0.join("src/sub/one")) {
                Ok(there) => assert_eq!(
                    seen,
                    Content::Present(&blob_hash(&there, ObjectFormat::Sha1)),
                    "{label} {watched}"
                ),
                Err(_) => assert_eq!(seen, Content::Absent, "{label} {watched}"),
            }
            mode(&repo, 0o755);
        }
    }
    Ok(())
}

/// A look that git ends, for a path behind a link that came meanwhile, asks the
/// watch no more whether the folders stood. Their news stays for the next one.
#[test]
fn a_swap_in_a_look_that_git_refuses_is_told_to_the_next_look() -> io::Result<()> {
    for watched in [true, false] {
        let repo = Repo::new_named(&format!("refused-{watched}"));
        repo.write("src/sub/one", "one");
        repo.write("made/dir/x", "x");
        repo.write(".gitignore", "made\n");
        repo.git(&["add", "."]);
        let swap = "mv src old; mkdir -p src/sub; echo other > src/sub/one; rm -rf old; \
                    mkdir -p made/real; ln -s real made/dir";
        let mut e = with_ignore(
            &repo,
            &format!("if [ -f .git/now ]; then rm .git/now; {swap}; fi"),
        )?;
        let extra = e.ledger.intern(b"made/dir/x")?;
        e.listing.set_extras(&[extra]);
        e.start()?;
        // As a build that makes it anew. Git status does not see it now.
        fs::remove_dir_all(repo.0.join("made"))?;
        if !watched {
            e.watch = Watch::commit(&repo.0, e.listing.watch_spec(&e.ledger)?, 0)?;
        }
        repo.write(".git/now", "");
        let why = e.stage(&full(), 1).err().expect("git refuses it");
        assert!(!repo.0.join(".git/now").exists());
        assert_eq!(why.kind(), io::ErrorKind::WouldBlock, "{why}");
        assert!(why.to_string().contains("symbolic link"), "{why}");
        if watched {
            let told = e.watch.drain(1_000).unwrap().paths;
            assert!(told.iter().any(|p| p == Path::new("src")), "{told:?}");
        }
        let pass = e.stage(&full(), 1_000)?;
        e.apply(pass)?;
        let other = blob_hash(b"other\n", ObjectFormat::Sha1);
        assert_eq!(e.hash("src/sub/one"), Content::Present(&other));
    }
    Ok(())
}

#[test]
fn inspected_files_match_disk_and_a_linked_folder_stays_opaque() -> io::Result<()> {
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
        "src/nested/item",
    ];
    let opaque = ["src/parent/file"];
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
    // An answer, but no proof of absence: a key looks at the disk again (032-546).
    for name in opaque {
        assert_eq!(e.hash(name), Content::Absent);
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

#[test]
fn check_ignore_edit_updates_the_accepted_hash() -> io::Result<()> {
    let repo = Repo::new();
    repo.write("file", "abc");
    fs::File::open(repo.0.join("file"))?
        .set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1))?;
    repo.git(&["add", "."]);
    let mut e = with_ignore(
        &repo,
        "if [ -f .git/edit ]; then printf xyz >file; /bin/ln file .git/alias; fi",
    )?;
    let pass = e
        .listing
        .stage(&mut e.ledger, &mut e.watch, &full(), 0, 4000)?;
    e.apply(pass)?;
    assert_eq!(
        e.hash("file"),
        Content::Present(&blob_hash(b"abc", ObjectFormat::Sha1))
    );
    repo.write(".git/edit", "");
    let pass = e.stage(&full(), 1)?;
    assert_eq!(fs::read(repo.0.join("file"))?, b"xyz");
    assert_eq!(pass.revision().changes().len(), 1);
    assert_eq!(pass.revision().updates().len(), 1);
    e.apply(pass)?;
    assert_eq!(e.listing.watch_spec(&e.ledger)?.hard_links.len(), 1);
    assert_eq!(
        e.hash("file"),
        Content::Present(&blob_hash(b"xyz", ObjectFormat::Sha1))
    );
    Ok(())
}

#[test]
fn check_ignore_retries_when_a_nested_checkout_disappears() -> io::Result<()> {
    let repo = Repo::new();
    repo.write(".gitignore", "inner/file\n");
    // The tracked sibling keeps status from reporting the nested checkout.
    repo.write("inner/foo", "ordinary");
    repo.git(&["add", "."]);
    let mut e = with_ignore(
        &repo,
        "if [ -f .git/edit ]; then mv .git/edit .git/done; mv inner/.git .git/prev; printf xyz >inner/file; fi",
    )?;
    let file = e.ledger.intern(b"inner/file")?;
    let missing = e.ledger.intern(b"missing")?;
    e.listing.set_extras(&[file, missing]);
    e.start()?;
    assert_eq!(e.ledger.hash(file), Content::Absent);

    repo.git(&["init", "-q", "inner"]);
    repo.write(".git/edit", "");
    match e.stage(&full(), 1) {
        Ok(pass) => panic!(
            "staged without ignore evidence: {:?}",
            pass.revision().changes()
        ),
        Err(err) => assert_eq!(err.kind(), io::ErrorKind::WouldBlock),
    }
    assert_eq!(e.ledger.hash(file), Content::Absent);

    let pass = e.stage(&full(), 2)?;
    let changes = pass.revision().changes();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].path, file);
    assert!(changes[0].old_hash.is_none());
    assert!(changes[0].ignored);
    e.apply(pass)?;
    assert_eq!(
        e.ledger.hash(file),
        Content::Present(&blob_hash(b"xyz", ObjectFormat::Sha1))
    );
    Ok(())
}

// The descriptor limit is process-wide. Only lower it in a fresh test process,
// which has no other test beside this one.
fn low_fd(run: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    if std::env::var_os("SQUEAL_LOW_FD_CHILD").is_some() {
        return run();
    }
    let status = Command::new("/bin/sh")
        .args(["-c", "ulimit -n 256 && exec \"$@\"", "sh"])
        .arg(std::env::current_exe()?)
        .arg("--exact")
        .arg(std::thread::current().name().unwrap())
        .env("SQUEAL_LOW_FD_CHILD", "1")
        .status()?;
    assert!(status.success(), "low-FD child: {status}");
    Ok(())
}

fn wide(label: &str, count: usize) -> Repo {
    let repo = Repo::new_named(label);
    for i in 0..count {
        repo.write(format!("a{i}/f"), "file");
    }
    repo
}

#[test]
fn low_fd_deep_descent_after_wide_group() -> io::Result<()> {
    low_fd(|| {
        let repo = wide("deep", 125);
        let item = format!("z/{}item", "sub/".repeat(69));
        repo.write(&item, "file");
        repo.git(&["add", "."]);
        let mut e = repo.start(Ledger::default())?;
        e.start()?;
        assert_eq!(e.ledger.number(), 0);
        assert_eq!(e.ledger.present().count(), 126);
        assert!(matches!(e.hash(item), Content::Present(_)));
        Ok(())
    })
}

#[test]
fn low_fd_concurrent_shallow_passes() -> io::Result<()> {
    low_fd(|| {
        let first = wide("first", 126);
        let second = wide("second", 126);
        first.git(&["add", "."]);
        second.git(&["add", "."]);
        let mut other = second.start(Ledger::default())?;
        std::thread::scope(|scope| {
            let one = scope.spawn(|| {
                let mut e = with_ignore(&first, ": >.git/ready; /bin/sleep 0.3")?;
                e.start()?;
                assert_eq!(e.ledger.present().count(), 126);
                Ok(())
            });
            let ready = first.0.join(".git/ready");
            let start = std::time::Instant::now();
            while !ready.exists() {
                assert!(!one.is_finished() && start.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(2));
            }
            other.start()?;
            assert_eq!(other.ledger.present().count(), 126);
            one.join().unwrap()
        })
    })
}
