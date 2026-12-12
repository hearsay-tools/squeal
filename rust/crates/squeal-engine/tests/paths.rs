use squeal_engine::paths::{PathId, PathTable};

#[test]
fn raw_names_do_not_alias_or_cross_worktrees() {
    assert_eq!(size_of::<PathId>(), 4);
    let mut paths = PathTable::default();
    let first = paths.intern(b"src/\xff").unwrap();
    let second = paths.intern("src/�".as_bytes()).unwrap();
    assert_ne!(first, second);
    assert_eq!(paths.intern(b"src/\xff").unwrap(), first);
    assert_eq!(paths.lookup(b"src/\xff"), Some(first));
    assert_eq!(paths.resolve(first), Some(b"src/\xff".as_slice()));
    assert_eq!(PathTable::default().resolve(first), None);
}

#[test]
fn only_normal_relative_git_names() {
    let mut paths = PathTable::default();
    for path in [
        "", "/abs", "src//x", "./src", "a/../b", "..", "src/", "a\0b",
    ] {
        assert!(paths.intern(path.as_bytes()).is_err(), "{path:?}");
    }
    assert!(paths.intern(b"src/a\\b\n").is_ok());
}
