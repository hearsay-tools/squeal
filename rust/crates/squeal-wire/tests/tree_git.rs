use squeal_json::JsString;
use squeal_wire::tree::{Tree, tree_pathspecs};
use std::ffi::OsString;
use std::fs;
#[cfg(target_os = "linux")]
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

struct Repo {
    root: PathBuf,
    git: PathBuf,
    env: Vec<(OsString, OsString)>,
}

impl Repo {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "squeal-tree-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap()
        ));
        fs::create_dir(&root).unwrap();
        let path = std::env::var_os("PATH").unwrap();
        let git = std::env::split_paths(&path)
            .map(|p| p.join("git"))
            .find(|p| p.is_absolute() && p.is_file())
            .unwrap();
        let repo = Repo {
            root,
            git,
            env: vec![
                ("PATH".into(), path),
                ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
                ("GIT_CONFIG_GLOBAL".into(), "/dev/null".into()),
            ],
        };
        repo.git(&["init", "-q"]);
        repo
    }

    fn git(&self, args: &[&str]) {
        let result = Command::new(&self.git)
            .args(["-c", "user.name=test", "-c", "user.email=test@example.org"])
            .args(args)
            .current_dir(&self.root)
            .env_clear()
            .envs(self.env.clone())
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    fn write(&self, path: impl AsRef<Path>, data: &str) {
        fs::write(self.root.join(path), data).unwrap();
    }

    fn tree(&self) -> Tree<'_> {
        Tree {
            root: &self.root,
            git: &self.git,
            env: &self.env,
            temp_dir: &self.root,
            timeout: Duration::from_secs(10),
        }
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

#[test]
fn exact_names_on_both_sides_of_both_caps() {
    let mut repo = Repo::new();
    repo.write(".gitignore", "bad-�.txt\n");
    repo.write("[x]", "literal");
    repo.write("gone", "deleted");
    #[cfg(target_os = "linux")]
    repo.write(std::ffi::OsStr::from_bytes(b"bad-\xff.txt"), "raw");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "tracked"]);
    fs::remove_file(repo.root.join("gone")).unwrap();
    repo.write("bad-�.txt", "ignored");
    repo.write("�.txt", "valid");
    repo.write("😀", "untracked");
    fs::create_dir(repo.root.join("dir")).unwrap();
    repo.write("dir/f", "nested");
    repo.env.push(("GIT_DIR".into(), "not-this-repo".into()));
    let tree = repo.tree();
    assert_eq!(
        tree.tree_paths().unwrap(),
        [".gitignore", "[x]", "dir/f", "gone", "😀", "�.txt"]
    );
    let mut asked = vec![
        "[x]".into(),
        "dir".into(),
        "bad-�.txt".into(),
        "😀".into(),
        "gone".into(),
        "[x]".into(),
        JsString::from_utf16(vec![0xd800, 46, 116, 120, 116]),
    ];
    let check = |paths: &[JsString], whole: bool| {
        assert_eq!(tree_pathspecs(paths).is_none(), whole);
        assert_eq!(tree.tree_paths_for(paths).unwrap(), ["[x]", "😀", "gone"]);
    };
    check(&asked, false);
    let mut bytes = asked.clone();
    let used: usize = tree_pathspecs(&bytes)
        .unwrap()
        .iter()
        .map(|s| s.len() + 1)
        .sum();
    let mut left = 16384 - used;
    for i in 0..80 {
        let size = left / (80 - i);
        left -= size;
        bytes.push(
            format!(
                "{i:02}{}",
                "ż".repeat((size - 13) / 2) + &"a".repeat((size - 13) % 2)
            )
            .into(),
        );
    }
    check(&bytes, false);
    bytes.last_mut().unwrap().push_str("x");
    check(&bytes, true);
    asked.extend((0..250).map(|i| format!("p{i}").into()));
    check(&asked, false);
    asked.push("overflow".into());
    check(&asked, true);
}

#[test]
fn deadline_covers_child_and_inherited_pipes() {
    let repo = Repo::new();
    // sh reads its first argument as a script. No PATH mutation or executable fixture.
    let tree = Tree {
        git: Path::new("/bin/sh"),
        timeout: Duration::from_millis(150),
        ..repo.tree()
    };
    for script in [
        "trap '' TERM; sleep 15",
        "sleep 15 & exit 0",
        "exec 1>&- 2>&-; sleep 15",
    ] {
        repo.write("ls-files", script);
        let start = Instant::now();
        let err = tree.tree_paths().unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::TimedOut, "{err}");
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
