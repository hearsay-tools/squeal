use squeal_code_pass::listings::*;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::tempdir;

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn init(root: &Path) {
    fs::create_dir_all(root).unwrap();
    git(root, &["init", "-q"]);
}

fn write(root: &Path, path: impl AsRef<Path>) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "content").unwrap();
}

// Include the original 2.4 MB regression: forwarding this list to Git would fail at spawn.
fn sizes(real: &[&str], mut check: impl FnMut(&[&str])) {
    check(real);
    let mut padded = |total, width, fits| {
        let mut paths = real.to_vec();
        let mut padding: Vec<_> = (paths.len()..total)
            .map(|i| format!("missing/{i}/"))
            .collect();
        if let Some(width) = width {
            let used: usize = paths.iter().map(|s| s.len()).sum::<usize>()
                + padding.iter().map(String::len).sum::<usize>();
            // A listing's slash costs exactly the argv separator byte it replaces.
            let mut remaining: usize = width - used;
            for path in &mut padding {
                let bytes = remaining.min(230);
                path.insert_str(0, &"ż".repeat(bytes / 2));
                if bytes % 2 == 1 {
                    path.insert(0, 'a');
                }
                remaining -= bytes;
            }
            assert_eq!(remaining, 0);
        } else if total > 101 {
            for path in &mut padding {
                path.insert_str(0, &"x".repeat(100));
            }
        }
        paths.extend(padding.iter().map(String::as_str));
        assert_eq!(fits_pathspecs(&listing_directories(&paths)), fits);
        check(&paths);
    };
    padded(100, None, true);
    padded(101, None, false);
    padded(90, Some(16_384), true);
    padded(90, Some(16_385), false);
    padded(24_000, None, false);
}

#[test]
fn tracked_untracked_and_removed_files_move_the_same_listings_at_every_size() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    init(root);
    fs::write(root.join(".gitignore"), "*.ignored\n").unwrap();
    for path in [
        "lib/[x]/added",
        "gone/tracked",
        "same/kept",
        "removed/staged",
    ] {
        write(root, path);
    }
    git(root, &["add", "--all"]);
    git(root, &["rm", "-qf", "removed/staged"]);
    fs::remove_file(root.join("gone/tracked")).unwrap();
    for path in ["new/untracked", "same/file.ignored", "library/outside"] {
        write(root, path);
    }
    write(root, "lost/untracked");
    fs::remove_file(root.join("lost/untracked")).unwrap();
    let before = [
        "gone/tracked",
        "removed/staged",
        "lost/untracked",
        "same/kept",
    ];
    let listings = [
        "lib/", "lib/[x]/", "gone/", "removed/", "lost/", "new/", "same/",
    ];
    sizes(&listings, |asked| {
        assert_eq!(
            listing_moves(root, &before, asked, &[]).unwrap(),
            ["gone/", "removed/", "lost/", "lib/", "lib/[x]/", "new/"]
        );
    });
    assert_eq!(listing_moves(root, &[], &["./"], &[]).unwrap(), ["./"]);
    assert_eq!(
        listing_moves(root, &[], &["lib/[x]/"], &[]).unwrap(),
        ["lib/[x]/"]
    );
}

#[test]
fn outside_untracked_links_never_reach_the_watcher_probe() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    init(root);
    write(root, "asked/file");
    symlink("asked", root.join("outside")).unwrap();
    // Any observed link builds a watch spec. Its submodule read would fail.
    fs::write(root.join(".gitmodules"), "[invalid\n").unwrap();
    assert!(linked_files(root, &["outside"], &[]).is_err());
    sizes(&["asked/"], |asked| {
        assert!(
            listing_moves(root, &["asked/file"], asked, &[])
                .unwrap()
                .is_empty()
        );
    });
}

#[test]
fn nested_repos_and_gitlinks_are_opaque() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    init(root);
    for repo in ["lib/nested", "lib/submodule"] {
        let sub = root.join(repo);
        init(&sub);
        write(&sub, "secret");
        git(&sub, &["add", "secret"]);
        git(
            &sub,
            &[
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.com",
                "commit",
                "-qm",
                "seed",
            ],
        );
    }
    git(root, &["add", "lib/submodule"]);
    assert!(listing_moves(root, &[], &["lib/"], &[]).unwrap().is_empty());
}

#[test]
fn links_obey_watcher_scope_even_with_a_symlinked_root() {
    let dir = tempdir().unwrap();
    let root = &dir.path().join("repo");
    init(root);
    let alias = dir.path().join("alias");
    symlink(root, &alias).unwrap();
    write(root, "target/file");
    write(root, "target/child/file");
    write(root, "target/nested/.git");
    write(root, "target/nested/hidden");
    write(root, "../sibling/file");
    write(root, "../foreign/.git");
    write(root, "../foreign/child/hidden");
    symlink("..", root.join("target/back")).unwrap();
    fs::create_dir(root.join("lib")).unwrap();
    fs::write(root.join("lib/.gitignore"), "ignored\nhidden/\n").unwrap();
    for (name, target) in [
        ("tracked", "../target"),
        ("other", "../../sibling"),
        ("root", ".."),
        ("parent", "../.."),
        ("ignored", "../target"),
        ("hidden", "../target"),
        ("foreign", "../../foreign/child"),
        ("cycle", "cycle"),
        ("broken", "missing"),
        ("file", "../target/file"),
    ] {
        symlink(target, root.join("lib").join(name)).unwrap();
    }
    git(root, &["add", "lib/tracked"]);
    let paths = [
        "lib/tracked",
        "lib/other",
        "lib/root",
        "lib/parent",
        "lib/hidden",
        "lib/foreign",
        "lib/cycle",
        "lib/broken",
        "lib/file",
    ];
    let mut links = paths.to_vec();
    links.extend(["lib/ignored", "lib/tracked/back"]);
    let files = linked_files(&alias, &links, &["lib/ignored", "lib/hidden/child/file"]).unwrap();
    let expected = [
        "lib/tracked/back",
        "lib/tracked/file",
        "lib/tracked/child/file",
        "lib/other/file",
    ];
    assert_eq!(files, expected.map(PathBuf::from));
    let mut before = paths.to_vec();
    before.push("lib/.gitignore");
    let asked = ["lib/", "lib/tracked/", "lib/other/"];
    assert_eq!(listing_moves(&alias, &before, &asked, &[]).unwrap(), asked);
    before.extend(expected);
    assert!(
        listing_moves(&alias, &before, &asked, &[])
            .unwrap()
            .is_empty()
    );
}

#[cfg(target_os = "linux")]
#[test]
fn git_index_names_are_not_utf8_replacement_characters() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let dir = tempdir().unwrap();
    let root = dir.path();
    init(root);
    write(root, OsStr::from_bytes(b"odd-\xff/deep/file"));
    write(root, OsStr::from_bytes(b"lib/bad-\xff.txt"));
    git(root, &["add", "--all"]);
    write(root, "odd-�/own.txt");
    sizes(&["odd-�/", "odd-�/deep/", "lib/"], |asked| {
        // The TS oracle decodes after filtering directories. Keep bytes through
        // the membership diff too: this replacement within lib/ must not vanish.
        let before = ["odd-�/own.txt", "lib/bad-�.txt"];
        assert_eq!(listing_moves(root, &before, asked, &[]).unwrap(), ["lib/"]);
        assert_eq!(
            listing_moves(root, &[], asked, &[]).unwrap(),
            ["lib/", "odd-�/"]
        );
    });
    fs::remove_file(root.join(OsStr::from_bytes(b"lib/bad-\xff.txt"))).unwrap();
    write(root, "lib/bad-�.txt");
    git(root, &["add", "lib/bad-�.txt"]);
    // A deleted raw name must not hide a distinct, present index entry.
    sizes(&["lib/"], |asked| {
        assert_eq!(listing_moves(root, &[], asked, &[]).unwrap(), ["lib/"]);
        assert!(
            listing_moves(root, &["lib/bad-�.txt"], asked, &[])
                .unwrap()
                .is_empty()
        );
    });
}

#[test]
fn a_failed_git_read_never_certifies_an_unchanged_listing() {
    let dir = tempdir().unwrap();
    assert!(listing_moves(dir.path(), &[], &[], &[]).unwrap().is_empty());
    assert!(listing_moves(dir.path(), &[], &["./"], &[]).is_err());
}

#[cfg(target_os = "linux")]
#[test]
fn listing_moves_many_fixture_matches_the_typescript_keeper() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let dir = tempdir().unwrap();
    let root = dir.path();
    init(root);
    for path in ["lib/a.txt", "lib/gone.txt", "other/c.txt"] {
        write(root, path);
    }
    write(root, OsStr::from_bytes(b"odd-\xff/deep/file"));
    git(root, &["add", "--all"]);
    fs::remove_file(root.join("lib/gone.txt")).unwrap();
    write(root, "lib/new.txt");
    write(root, "odd-�/own.txt");
    symlink("../other", root.join("lib/link")).unwrap();
    symlink("other", root.join("outside")).unwrap();
    sizes(&["lib/", "odd-�/", "odd-�/deep/", "other/"], |asked| {
        let mut before = vec!["lib/a.txt", "lib/gone.txt", "other/c.txt"];
        assert_eq!(
            listing_moves(root, &before, asked, &[]).unwrap(),
            ["lib/", "odd-�/"]
        );
        before.push("odd-�/own.txt");
        assert_eq!(listing_moves(root, &before, asked, &[]).unwrap(), ["lib/"]);
    });
}
