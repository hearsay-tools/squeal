//! `capacity.projects`' key for each git layout, and two worktrees of one repository sharing it.

use crate::fixture::*;
use squeal_daemon::host_pool::settings::repository_root;

#[test]
fn every_layout_names_the_repository_typescript_names() {
    let l = Layouts::new("layouts");
    let real = |rel: &str| std::fs::canonicalize(l.tmp.path(rel)).unwrap();
    let root = |t: Tree| repository_root(&t.root, &t.common);
    assert_eq!(root(l.main()), l.tmp.path("main"));
    assert_eq!(
        root(l.linked()),
        real("main"),
        "a linked worktree: the common dir's parent"
    );
    // Git records no main worktree for a bare repository, nor for a linked worktree of a
    // `--separate-git-dir` one: the common dir names them.
    assert_eq!(root(l.bare()), real("bare.git"));
    assert_eq!(root(l.separate()), l.tmp.path("sep-main"));
    assert_eq!(root(l.separate_linked()), real("sep.git"));
    assert_eq!(root(l.submodule()), l.tmp.path("super/m"));
    assert_eq!(
        root(l.submodule_linked()),
        real("super/m"),
        "core.worktree names it"
    );
}

#[test]
fn a_root_is_kept_as_spelled_when_it_is_the_main_worktree() {
    let l = Layouts::new("spelling");
    let link = l.tmp.path("main-link");
    std::os::unix::fs::symlink(l.tmp.path("main"), &link).unwrap();
    let common = l.main().common;
    assert_eq!(repository_root(&link, &common), link);
    // A found candidate is its real path, even when the common dir is spelled through a link.
    let linked = l.linked();
    assert_eq!(
        repository_root(&linked.root, &link.join(".git")),
        std::fs::canonicalize(l.tmp.path("main")).unwrap()
    );
}

#[test]
fn an_unusable_layout_names_the_common_dir_without_blocking() {
    let l = Layouts::new("unusable");
    let linked = l.linked();
    // The common dir's parent loses its `.git`: nothing names a main worktree.
    std::fs::rename(l.tmp.path("main/.git"), l.tmp.path("moved.git")).unwrap();
    let common = l.tmp.path("moved.git");
    assert_eq!(repository_root(&linked.root, &common), common);
    // A FIFO with no writer as the common dir's config: TypeScript blocks; here it is unread.
    let s = l.submodule_linked();
    let config = s.common.join("config");
    std::fs::remove_file(&config).unwrap();
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &config,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
        0,
    )
    .unwrap();
    assert_eq!(
        repository_root(&s.root, &s.common),
        s.common,
        "core.worktree unread"
    );
}

#[test]
fn an_oversized_dot_git_file_is_unread() {
    let l = Layouts::new("oversized");
    let sep = l.separate();
    let text = format!("gitdir: {}\n{}", sep.common.display(), " ".repeat(1 << 20));
    std::fs::write(sep.root.join(".git"), text).unwrap();
    // TypeScript reads it whole and names `sep-main`; over 1 MiB it is unread here.
    assert_eq!(repository_root(&sep.root, &sep.common), sep.common);
}
