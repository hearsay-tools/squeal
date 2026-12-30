use super::*;
use std::os::unix::fs::symlink;

struct Tree(PathBuf);
impl Tree {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("squeal-install-{name}-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn put(&self, path: &str, data: &str) {
        let p = self.0.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, data).unwrap();
    }
    fn wait(&self) -> Option<MissingInstall> {
        Gate::default().read(&self.0).unwrap()
    }
}
impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
const DECLARES: &str = r#"{"dependencies":{"example":"2"}}"#;

#[test]
fn only_the_root_declares_an_install() {
    let t = Tree::new("root");
    t.put("sub/package.json", DECLARES);
    t.put("package-lock.json", "{}");
    assert!(t.wait().is_none());
    for no in [
        "{",
        "null",
        r#"{"dependencies":[],"devDependencies":{},"peerDependencies":{"p":"1"}}"#,
    ] {
        t.put("package.json", no);
        assert!(t.wait().is_none());
    }
    for yes in [
        DECLARES,
        r#"{"optionalDependencies":["p"]}"#,
        r#"{"workspaces":["not-yet-created/*"]}"#,
    ] {
        t.put("package.json", yes);
        assert_eq!(t.wait().unwrap().command, "npm ci");
    }
}

#[test]
fn every_declaring_workspace_or_the_root_needs_a_local_install() {
    let t = Tree::new("members");
    t.put(
        "package.json",
        r#"{"workspaces":{"packages":["!pkgs/x","pkgs/?","other/**"]},"packageManager":"pnpm@10"}"#,
    );
    t.put("pnpm-lock.yaml", "");
    for p in [
        "pkgs/a",
        "pkgs/b",
        "pkgs/x",
        "pkgs/xx",
        "other/y/z",
        "other/.cache",
        "other/node_modules/ignore",
        "other/1/2/3/4/5",
    ] {
        t.put(&format!("{p}/package.json"), DECLARES);
    }
    t.put("pkgs/c/package.json", "{}");
    assert!(t.wait().unwrap().workspaces.is_empty());
    t.put("pkgs/a/node_modules/.pnpm/lock.yaml", "");
    let wait = t.wait().unwrap();
    assert_eq!(wait.command, "pnpm install --frozen-lockfile");
    assert_eq!(wait.workspaces, ["other/y/z", "pkgs/b"]);
    t.put("other/y/z/node_modules/.package-lock.json", "{}");
    symlink(
        t.0.join("pkgs/a/node_modules"),
        t.0.join("pkgs/b/node_modules"),
    )
    .unwrap();
    assert!(t.wait().is_none());
    fs::remove_file(t.0.join("pkgs/b/node_modules")).unwrap();
    t.put("node_modules/.yarn-state.yml", "");
    assert!(t.wait().is_none());
}

#[test]
fn committed_bun_locks_and_pnp_loaders_are_not_an_install_alone() {
    let t = Tree::new("committed");
    t.put("package.json", DECLARES);
    t.put("bun.lockb", "");
    assert!(t.wait().is_some());
    fs::create_dir(t.0.join("node_modules")).unwrap();
    assert!(t.wait().is_none());
    t.put(".pnp.cjs", "");
    t.put("yarn.lock", "");
    assert_eq!(t.wait().unwrap().command, "yarn install --immutable");
    t.put(".yarn/install-state.gz", "");
    let mut gate = Gate::default();
    assert!(gate.read(&t.0).unwrap().is_none());
    fs::remove_file(t.0.join(".yarn/install-state.gz")).unwrap();
    assert!(gate.moved());
    assert!(gate.read(&t.0).unwrap().is_some());
}

#[test]
fn a_fresh_lock_can_confirm_an_empty_optional_install() {
    let t = Tree::new("optional");
    t.put(
        "package.json",
        r#"{"optionalDependencies":{"example":"2"}}"#,
    );
    t.put("node_modules/.package-lock.json", "{}");
    t.put("node_modules/example/index.js", "");
    let mut gate = Gate::default();
    assert!(gate.read(&t.0).unwrap().is_none());
    for cache in [".vite", ".cache", ".vitest"] {
        t.put(&format!("node_modules/{cache}/data"), "");
        assert!(!gate.moved(), "{cache} did not remove the install");
    }
    fs::remove_dir_all(t.0.join("node_modules/example")).unwrap();
    assert!(gate.moved());
    assert!(gate.read(&t.0).unwrap().is_some());
    t.put("node_modules/.package-lock.json", r#"{"packages":{}}"#);
    assert!(gate.read(&t.0).unwrap().is_none());
}

#[test]
fn only_star_and_question_mark_are_wildcards_in_a_workspace_name() {
    let t = Tree::new("literals");
    t.put("package.json", r#"{"workspaces":["packages/!{a,b}[x]*"]}"#);
    t.put("packages/!{a,b}[x]y/package.json", DECLARES);
    t.put("packages/!{a,b}[x]y/node_modules/.package-lock.json", "{}");
    assert!(t.wait().is_none());
}
