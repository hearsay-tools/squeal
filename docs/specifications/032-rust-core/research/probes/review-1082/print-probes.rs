// Included only in a disposable runner checkout's shared_walks module.
use super::*;
use std::{fs, sync::atomic::{AtomicU64, Ordering}};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!("review1082-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn put(&self, path: &str, bytes: &str) {
        let to = self.0.join(path);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::write(to, bytes).unwrap();
    }
    fn tree(&self) -> Tree {
        let mut t = Tree::new(&self.0).unwrap();
        t.whole().unwrap();
        t
    }
    fn print(&self, paths: &[&str], aliases: &[String]) -> Digest {
        self.tree().print(paths.iter().copied(), aliases).unwrap().0
    }
    fn whole(&self) -> Digest {
        Tree::new(&self.0).unwrap().whole().unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) { fs::remove_dir_all(&self.0).unwrap(); }
}
fn project() -> Project {
    Project { name: "app".into(), folder: "".into(), said: [8; 32], files: vec![],
        walks: WalkSettings { settings: "".into(), targets: vec![], folders: vec![] } }
}

#[test]
fn review1082_near_names_reject_new_extension() {
    let f = Fixture::new(); f.put("src/pick.js", "export const value = 1;");
    let old = f.print(&["src/pick.js"], &[]);
    f.put("src/pick.ts", "export const value = 2;");
    assert_ne!(old, f.print(&["src/pick.js"], &[]));
}

#[test]
fn review1082_manifest_bytes_reject_changed_import_mapping() {
    let f = Fixture::new(); f.put("src/test.js", "import '#x';");
    f.put("package.json", r##"{"imports":{"#x":"./a.js","#y":"./b.js"}}"##);
    let old = f.print(&["src/test.js"], &[]);
    f.put("package.json", r##"{"imports":{"#x":"./b.js","#y":"./a.js"}}"##);
    assert_ne!(old, f.print(&["src/test.js"], &[]));
}

#[test]
fn review1082_links_reject_retargeted_workspace_path() {
    let f = Fixture::new(); f.put("a/value.js", "export default 1;"); f.put("b/value.js", "export default 1;");
    std::os::unix::fs::symlink("a", f.0.join("chosen")).unwrap();
    let old = f.whole();
    fs::remove_file(f.0.join("chosen")).unwrap();
    std::os::unix::fs::symlink("b", f.0.join("chosen")).unwrap();
    assert_ne!(old, f.whole());
}

#[test]
fn review1082_tsconfig_reject_changed_extended_compiler_input() {
    let f = Fixture::new();
    f.put("tsconfig.json", r#"{"extends":"./compiler/base.json"}"#);
    f.put("compiler/base.json", r#"{"compilerOptions":{"jsx":"react"}}"#);
    let old = f.whole();
    f.put("compiler/base.json", r#"{"compilerOptions":{"jsx":"preserve"}}"#);
    assert_ne!(old, f.whole());
}

#[test]
fn review1082_public_names_reject_new_public_import() {
    let f = Fixture::new(); f.put("public/a.txt", "same");
    let old = f.tree().served("public").unwrap();
    f.put("public/b.txt", "same");
    assert_ne!(old, f.tree().served("public").unwrap());
}

#[test]
fn review1082_alias_target_reject_new_file_at_formerly_missing_target() {
    let f = Fixture::new(); f.put("test.js", "import 'chosen';");
    let targets = vec!["src/chosen".into()];
    let old = f.print(&["test.js"], &targets);
    f.put("src/chosen.ts", "export default 1;");
    assert_ne!(old, f.print(&["test.js"], &targets));
}

#[test]
fn review1082_install_fingerprint_reject_changed_install() {
    let f = Fixture::new();
    f.put("node_modules/.package-lock.json", r#"{"lockfileVersion":3,"packages":{"node_modules/pkg":{"version":"1.0.0"}}}"#);
    f.put("node_modules/pkg/package.json", r#"{"name":"pkg","version":"1.0.0"}"#);
    f.put("node_modules/pkg/index.js", "export default 1;");
    let old = look(&f.0, &[project()]).unwrap().1;
    assert_eq!(old.len(), 1);
    f.put("node_modules/.package-lock.json", r#"{"lockfileVersion":3,"packages":{"node_modules/pkg":{"version":"2.0.0"}}}"#);
    f.put("node_modules/pkg/package.json", r#"{"name":"pkg","version":"2.0.0"}"#);
    let new = look(&f.0, &[project()]).unwrap().1;
    assert_eq!(new.len(), 1);
    assert_ne!(old, new);
}

#[test]
fn review1082_change_time_refuses_walk_asked_before_current_file() {
    let f = Fixture::new(); let source = "export default 1;";
    f.put("test.js", source);
    let imports = squeal_wire::runner::FileImports {
        path: Arc::from("test.js"), sha1: squeal_keys::digest::sha1_hex(&[source.as_bytes()]),
        static_paths: vec![], dynamic: vec![],
    };
    let walk = Closure { test_file: TestFileRef::new("app", "test.js"), paths: vec![Arc::from("test.js")],
        packages: Some(squeal_keys::packages::RunnerPackages { imports: vec![], runner: vec![], builtins: vec![] }),
        imports: Some(vec![Arc::new(imports)]), globs: None, own_walk: false };
    let scope = HashMap::from([("app".to_owned(), [4; 32])]);
    let asked = now() - 1_000_000_000;
    let kept = keepable(&mut f.tree(), (&scope, &scope), &[project()], vec![(walk, asked)]);
    assert!(kept.is_empty());
}
