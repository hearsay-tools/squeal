//! 032-1225: which pass says that files were only written where they are.
use super::*;
use std::{
    fs::Permissions,
    os::unix::fs::{PermissionsExt, symlink},
};

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn only_a_pass_of_plain_writes_names_its_files() {
    let t = &Scratch::new("pending-writes");
    let root = t.0.join("repo");
    for name in ["note.txt", "gone.txt", "from.txt", "link.txt"] {
        t.write(name, "0");
    }
    symlink("note.txt", root.join("prior.txt")).unwrap();
    fs::create_dir(root.join("sub")).unwrap();
    t.write("sub/in.txt", "0");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    result(&mut e, 0);
    let mut now = 0;
    let mut after = |change: &dyn Fn(), told: bool| {
        until(|| {
            pump(&mut e, now);
            e.control().ready && !e.control().running && e.pending().is_none()
        });
        change();
        if told {
            e.reconcile();
        }
        let mut said = None;
        until(|| {
            now += 25;
            e.step(now, 1000).unwrap();
            let Some((token, write)) = e.pending() else {
                return false;
            };
            // Another pass can read a file again that was written just before.
            let read = matches!(&write, Write::Revision(r) if !r.updates().is_empty());
            let paths = e.pending_writes();
            let news = read && paths.as_ref().is_none_or(|p| !p.is_empty());
            if news {
                said = Some(paths.map(|p| p.into_iter().map(str::to_owned).collect::<Vec<_>>()));
            }
            e.ack(token).unwrap();
            news
        });
        said.unwrap()
    };
    let one = |path: &str| Some(vec![path.to_owned()]);
    let write = |path: &'static str, text: &'static str| move || t.write(path, text);
    assert_eq!(after(&write("note.txt", "1"), false), one("note.txt"));
    // The same text once more moves only what the file system knows of it.
    assert_eq!(after(&write("note.txt", "1"), false), one("note.txt"));
    assert_eq!(after(&write("sub/in.txt", "1"), false), one("sub/in.txt"));
    let both = || {
        t.write("note.txt", "2");
        t.write("sub/in.txt", "2");
    };
    let two = after(&both, false).unwrap();
    assert_eq!(two, ["note.txt", "sub/in.txt"]);
    // An editor and an agent save like this.
    let save = || {
        t.write("note.txt.tmp.1.a", "3");
        fs::rename(root.join("note.txt.tmp.1.a"), root.join("note.txt")).unwrap();
    };
    assert_eq!(after(&save, false), one("note.txt"));

    assert_eq!(after(&write("new.txt", "1"), false), None);
    let remove = || fs::remove_file(root.join("gone.txt")).unwrap();
    assert_eq!(after(&remove, false), None);
    let rename = || fs::rename(root.join("from.txt"), root.join("to.txt")).unwrap();
    assert_eq!(after(&rename, false), None);
    let relink = || {
        fs::remove_file(root.join("link.txt")).unwrap();
        symlink("note.txt", root.join("link.txt")).unwrap();
    };
    assert_eq!(after(&relink, false), None);
    let beside = || {
        t.write("note.txt", "4");
        t.write("another.txt", "1");
    };
    assert_eq!(after(&beside, false), None);
    // A look at all files can be there before the event of the write.
    assert_eq!(after(&write("note.txt", "5"), true), one("note.txt"));
    assert_eq!(after(&write("third.txt", "1"), true), None);
    let remove = || fs::remove_file(root.join("third.txt")).unwrap();
    assert_eq!(after(&remove, true), None);
    let mode =
        || fs::set_permissions(root.join("note.txt"), Permissions::from_mode(0o755)).unwrap();
    assert_eq!(after(&mode, true), one("note.txt"));
    // A link that becomes a file, and back. Git has the same bytes for a link
    // and for a file with the name that it leads to.
    let prior = root.join("prior.txt");
    for told in [true, false] {
        for text in ["1", "note.txt"] {
            let file = || {
                fs::remove_file(&prior).unwrap();
                fs::write(&prior, text).unwrap();
            };
            assert_eq!(after(&file, told), None, "to a file: {text}, {told}");
            let link = || {
                fs::remove_file(&prior).unwrap();
                symlink("note.txt", &prior).unwrap();
            };
            assert_eq!(after(&link, told), None, "to a link: {text}, {told}");
        }
    }
    let commit = || {
        t.write("note.txt", "6");
        let git = |args: &[&str]| {
            let mut git = Command::new("/usr/bin/git");
            let git = git.env_clear().arg("-C").arg(&root).args(args);
            assert!(git.status().unwrap().success());
        };
        git(&["add", "note.txt"]);
        git(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.org",
            "commit",
            "-qm",
            "one",
        ]);
    };
    assert_eq!(after(&commit, false), None);
    // The watch loses events when its folder is moved.
    let lose = || {
        let away = t.0.join("away");
        fs::rename(&root, &away).unwrap();
        fs::write(away.join("note.txt"), "7").unwrap();
        fs::write(away.join("sub/in.txt"), "7").unwrap();
        fs::rename(&away, &root).unwrap();
    };
    // macOS can keep them all. Then both names are told, never one of them.
    let lost = after(&lose, false);
    let kept = cfg!(target_os = "macos") && lost.as_ref() == Some(&two);
    assert!(kept || lost.is_none(), "{lost:?}");
    e.shutdown().unwrap();
}
