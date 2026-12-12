use squeal_worktree::{WorktreeEnv, path_first};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

#[test]
fn native_registration_needs_no_node_and_supplies_the_entire_environment() {
    let raw = OsStr::from_bytes(b"not-utf8-\xff");
    let env = WorktreeEnv::new(
        "/repo".into(),
        "/scratch".into(),
        "/fallback".into(),
        "/usr/bin/git".into(),
        None,
        [
            (OsString::from("RAW"), raw.to_owned()),
            ("TMPDIR".into(), "/stale".into()),
        ]
        .into(),
    )
    .unwrap();
    assert!(env.session_node().is_none());
    assert_eq!(env.git(), Path::new("/usr/bin/git"));
    let child = env.command(env.git()).unwrap();
    assert_eq!(child.get_current_dir(), Some(Path::new("/repo")));
    let vars: std::collections::BTreeMap<_, _> = child.get_envs().collect();
    assert_eq!(vars[OsStr::new("RAW")], Some(raw));
    assert_eq!(vars[OsStr::new("HOME")], Some(OsStr::new("/fallback")));
    assert_eq!(vars[OsStr::new("TMPDIR")], Some(OsStr::new("/scratch")));
    assert!(!vars.contains_key(OsStr::new("PATH")));
    assert!(env.command(Path::new("git")).is_err());
}

#[test]
fn pinned_bin_goes_first_without_an_empty_suffix() {
    let binary = Path::new("/n/bin/node");
    for path in [None, Some(OsStr::new(""))] {
        assert_eq!(path_first(binary, path).unwrap(), "/n/bin");
    }
    let path = OsStr::from_bytes(b"/x\xff:/bin");
    assert_eq!(
        path_first(binary, Some(path)).unwrap().as_bytes(),
        b"/n/bin:/x\xff:/bin"
    );
}

#[test]
fn no_registration_path_can_be_daemon_relative() {
    for i in 0..5 {
        let mut paths = ["/repo", "/temp", "/fallback", "/git", "/node"];
        paths[i] = "relative";
        let [root, temp, home, git, node] = paths.map(std::path::PathBuf::from);
        assert!(WorktreeEnv::new(root, temp, home, git, Some(node), Default::default()).is_err());
    }
    assert!(path_first(Path::new("/a:b/node"), None).is_err());
}

#[test]
fn invalid_os_entries_cannot_smuggle_another_home_into_a_child() {
    for (name, value) in [("HOME=other", "bad"), ("RAW", "a\0b"), ("RAW\0", "bad")] {
        let vars = [(name.into(), value.into())].into();
        assert!(
            WorktreeEnv::new(
                "/repo".into(),
                "/tmp".into(),
                "/fallback".into(),
                "/git".into(),
                None,
                vars
            )
            .is_err()
        );
    }
}
