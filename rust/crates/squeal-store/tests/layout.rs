//! Spec 032 D10: the worktree root, the common dir and the store paths, read from the filesystem
//! as `src/core/fs/git-layout.ts` reads them, and the worktree and clone ids of
//! `test/contracts/keys/vectors.jsonl`.

mod common;

use std::fs;
use std::path::Path;

use common::{TempDir, contract};
use squeal_json::Value;
use squeal_store::StoreKind;
use squeal_store::layout::{
    StorePaths, clone_id_of, find_worktree_root, resolve_common_dir, worktree_id_for,
    worktree_id_of_real_path,
};

/// The `(input field, output)` of every vector of `kind`.
fn vectors(kind: &str, field: &str) -> Vec<(String, String)> {
    contract("keys/vectors.jsonl")
        .lines()
        .skip(1)
        .filter_map(|line| {
            let Value::Object(vector) = squeal_json::parse(line).unwrap() else {
                panic!()
            };
            if vector.get("kind") != Some(&Value::from(kind)) {
                return None;
            }
            let Some(Value::Object(input)) = vector.get("input") else {
                panic!("{line}")
            };
            let (Some(path), Some(output)) = (
                input.get(field).and_then(Value::as_str),
                vector.get("output").and_then(Value::as_str),
            ) else {
                panic!("{line}")
            };
            Some((path.to_owned(), output.to_owned()))
        })
        .collect()
}

#[test]
fn reproduces_the_worktree_id_vectors() {
    let cases = vectors("worktreeId", "realPath");
    assert_eq!(cases.len(), 2);
    for (real_path, id) in cases {
        assert_eq!(worktree_id_of_real_path(&real_path), id, "{real_path}");
    }
}

#[test]
fn reproduces_the_clone_id_vectors() {
    let cases = vectors("cloneId", "commonDir");
    assert_eq!(cases.len(), 2);
    for (common_dir, id) in cases {
        assert_eq!(clone_id_of(&common_dir), id, "{common_dir}");
    }
}

fn real(path: &Path) -> std::path::PathBuf {
    fs::canonicalize(path).unwrap()
}

#[test]
fn a_main_worktree_is_its_own_common_dir() {
    let dir = TempDir::new("layout-main");
    let root = dir.path().join("app");
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::create_dir_all(root.join("src/deep")).unwrap();
    let found = find_worktree_root(&root.join("src/deep")).unwrap();
    assert_eq!(found, real(&root));
    assert_eq!(
        resolve_common_dir(&found).unwrap(),
        Some(real(&root.join(".git")))
    );
    // A path that does not exist yet still finds the worktree that would hold it, its symlinks
    // unresolved, as in TypeScript (macOS's temporary directory sits behind one).
    assert_eq!(
        find_worktree_root(&root.join("src/new/file.ts")).unwrap(),
        root
    );
    let id = worktree_id_for(&root).unwrap();
    assert_eq!(id, worktree_id_of_real_path(&real(&root).to_string_lossy()));
}

#[test]
fn a_linked_worktree_follows_gitdir_and_commondir() {
    let dir = TempDir::new("layout-linked");
    let main = dir.path().join("main");
    let linked_git = main.join(".git/worktrees/feature");
    fs::create_dir_all(&linked_git).unwrap();
    fs::write(linked_git.join("commondir"), "../..\n").unwrap();
    let feature = dir.path().join("feature");
    fs::create_dir_all(&feature).unwrap();
    fs::write(
        feature.join(".git"),
        "gitdir: ../main/.git/worktrees/feature\n",
    )
    .unwrap();
    assert_eq!(find_worktree_root(&feature).unwrap(), real(&feature));
    assert_eq!(
        resolve_common_dir(&feature).unwrap(),
        Some(real(&main.join(".git")))
    );
}

#[test]
fn a_gitdir_without_commondir_is_its_own_common_dir() {
    // A submodule: `.git` names `<super>/.git/modules/<name>`, which holds no `commondir`.
    let dir = TempDir::new("layout-submodule");
    let module_git = dir.path().join("super/.git/modules/lib");
    fs::create_dir_all(&module_git).unwrap();
    let lib = dir.path().join("super/lib");
    fs::create_dir_all(&lib).unwrap();
    fs::write(
        lib.join(".git"),
        format!("gitdir: {}\n", module_git.display()),
    )
    .unwrap();
    assert_eq!(resolve_common_dir(&lib).unwrap(), Some(real(&module_git)));
}

#[test]
fn an_unusable_git_entry_has_no_common_dir() {
    let dir = TempDir::new("layout-unusable");
    let no_line = dir.path().join("a");
    fs::create_dir_all(&no_line).unwrap();
    fs::write(no_line.join(".git"), "not a gitdir line\n").unwrap();
    assert_eq!(resolve_common_dir(&no_line).unwrap(), None);
    let gone = dir.path().join("b");
    fs::create_dir_all(&gone).unwrap();
    fs::write(gone.join(".git"), "gitdir: ../nowhere/.git/worktrees/b\n").unwrap();
    assert_eq!(resolve_common_dir(&gone).unwrap(), None);
    assert_eq!(resolve_common_dir(dir.path()).unwrap(), None);
}

#[test]
fn the_stores_sit_under_the_common_dir() {
    let paths = StorePaths::of(Path::new("/repo/.git"));
    assert_eq!(paths.dir, Path::new("/repo/.git/squeal"));
    assert_eq!(
        paths.path(StoreKind::Main),
        Path::new("/repo/.git/squeal/store.sqlite")
    );
    assert_eq!(
        paths.path(StoreKind::Code),
        Path::new("/repo/.git/squeal/code.sqlite")
    );
    assert_eq!(
        paths.path(StoreKind::Lint),
        Path::new("/repo/.git/squeal/lint.sqlite")
    );
}
