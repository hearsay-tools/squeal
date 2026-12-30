//! 032-1202: at the revision commit, before rekeying or running again.
use super::*;

fn changed(repo: &Repo, write: impl FnOnce()) -> Vec<String> {
    let mut own = Tree {
        repo,
        root: &repo.root,
        j: repo.start("own"),
    };
    own.current();
    assert!(own.without_key().is_empty());
    write();
    own.j.engine_mut().reconcile();
    own.j.engine_mut().step(1, 1000).unwrap();
    assert!(matches!(
        own.j.engine().pending(),
        Some((_, Write::Revision(_)))
    ));
    assert!(commit(&mut own.j).is_empty());
    let withdrawn = own.without_key();
    own.proven();
    own.j.retire().unwrap();
    withdrawn
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_gone_folder_returns_with_one_input() {
    let repo = repo();
    fs::write(repo.root.join(".gitignore"), "node_modules/\n.tmp/\n").unwrap();
    repo.fault_db()
        .execute(
            "INSERT INTO meta(key,value) VALUES ('observed.app',?)",
            [r#"{"1.test.mjs":[".tmp/a/src/file",".tmp/b/src/file"]}"#],
        )
        .unwrap();
    let withdrawn = changed(&repo, || {
        fs::create_dir_all(repo.root.join(".tmp/b/src")).unwrap();
        fs::write(repo.root.join(".tmp/b/src/file"), "appeared").unwrap();
    });
    assert!(withdrawn.iter().any(|f| f == "1.test.mjs"), "{withdrawn:?}");
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_new_name_can_shadow_another_tests_import() {
    let repo = repo();
    fs::write(repo.root.join(".gitignore"), "node_modules/\n.build/\n").unwrap();
    let folder = repo.root.join(".build/listed");
    fs::create_dir_all(folder.join("pkg")).unwrap();
    fs::write(folder.join("pkg/index.js"), "module.exports = 1;").unwrap();
    fs::write(
        repo.root.join("1.test.mjs"),
        r#"import test from 'node:test';
import {createRequire} from 'node:module';
const load = createRequire(import.meta.url);
test('loads', () => { if (load('./.build/listed/pkg') !== 1) throw Error('shadowed'); });"#,
    )
    .unwrap();
    repo.fault_db()
        .execute(
            "INSERT INTO meta(key,value) VALUES ('observed.app',?)",
            [r#"{"2.test.mjs":[".build/listed/"]}"#],
        )
        .unwrap();
    let withdrawn = changed(&repo, || {
        fs::write(folder.join("pkg.js"), "module.exports = 2;").unwrap();
    });
    for reader in ["1.test.mjs", "2.test.mjs"] {
        assert!(
            withdrawn.iter().any(|f| f == reader),
            "{reader}: {withdrawn:?}"
        );
    }
}
