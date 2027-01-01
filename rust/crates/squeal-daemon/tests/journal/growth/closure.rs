//! 032-1347. The record of reads that all worktrees share names only what no
//! walk names. A key has the walk beside the record, so no key moves by it, and
//! an import of one worktree is no input of a test in the others.
use super::*;
use squeal_json::{Value, parse};
use std::collections::BTreeSet;

mod any_order;
mod marks;

const X: &str = "x.test.mjs";

/// How one module has another one.
#[derive(Clone, Copy, PartialEq)]
enum By {
    /// The walk names it.
    Import,
    /// Only a run tells it.
    Run,
    /// As well, and the walk knows that something is missing.
    Computed,
}
use By::{Computed, Import, Run};

/// A module that has these others: `a<n>.mjs`.
fn module(others: &[(usize, By)], mark: usize) -> String {
    let lines = others.iter().map(|(n, by)| match by {
        Import => format!("import './a{n}.mjs';\n"),
        Run => format!("await eval('imp' + 'ort(\"./a' + {n} + '.mjs\")');\n"),
        Computed => format!("await import(['./a{n}', 'mjs'].join('.'));\n"),
    });
    format!("{}export default {mark};\n", lines.collect::<String>())
}

/// `x.test.mjs` imports `a0`, that one `a1`, and that one `a2`.
fn chain() -> Repo {
    chain_with(|_| {})
}

fn chain_with(more: impl FnOnce(&Path)) -> Repo {
    repo_with(|root| {
        let test = "import test from 'node:test';\nimport './a0.mjs';\ntest('works', () => {});\n";
        fs::write(root.join(X), test).unwrap();
        for n in 0..6 {
            let others: &[_] = if n < 2 { &[(n + 1, Import)] } else { &[] };
            fs::write(root.join(format!("a{n}.mjs")), module(others, 0)).unwrap();
        }
        more(root);
    })
}

fn tree<'a>(repo: &'a Repo, root: &'a Path, name: &str) -> Tree<'a> {
    let j = repo.at(root, name);
    let mut tree = Tree { repo, root, j };
    tree.current();
    tree
}

fn recorded(repo: &Repo) -> BTreeSet<String> {
    let raw: Option<String> = repo.read(|tx| {
        use rusqlite::OptionalExtension;
        let sql = "SELECT value FROM meta WHERE key='observed.app'";
        tx.query_row(sql, [], |r| r.get(0)).optional()
    });
    let raw = parse(raw.as_deref().unwrap_or("{}")).unwrap();
    let names = raw[X].as_array().into_iter().flatten();
    names.filter_map(Value::as_str).map(str::to_owned).collect()
}

fn runs(repo: &Repo) -> i64 {
    repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0)))
}

fn names(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(|name| name.to_string()).collect()
}

/// Writes a file, and waits for all that this starts. Did the test run?
fn touch(tree: &mut Tree<'_>, name: &str, text: &str) -> bool {
    let before = runs(tree.repo);
    fs::write(tree.root.join(name), text).unwrap();
    tree.j.sync_shared().unwrap();
    if tree.j.engine_mut().confirm_inputs(1000).unwrap() {
        tree.j.engine_mut().reconcile();
    } else if tree.j.engine().pending().is_some() {
        commit(&mut tree.j);
        tree.proven();
    }
    tree.current();
    tree.proven();
    runs(tree.repo) > before
}

/// The red test that came first. A store of an earlier beta names the whole
/// walk in its record. Without these names every key is the same one.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn no_key_moves_when_the_record_loses_what_the_walk_names() {
    let repo = chain();
    let peer = repo.linked();
    let mut own = tree(&repo, &repo.root, "own");
    assert!(touch(&mut own, "a2.mjs", &module(&[(3, Run)], 1)));
    assert_eq!(recorded(&repo), names(&["a3.mjs"]));
    let other = tree(&repo, &peer, "other");
    let keys = [own.keys(), other.keys()];
    own.j.retire().unwrap();
    other.j.retire().unwrap();
    let ran = runs(&repo);
    let brief = r#"{"x.test.mjs":["a3.mjs"]}"#;
    let long = r#"{"x.test.mjs":["a0.mjs","a1.mjs","a2.mjs","a3.mjs","x.test.mjs"]}"#;
    for (n, record) in [long, brief, long].iter().enumerate() {
        let sql = "UPDATE meta SET value=? WHERE key='observed.app'";
        assert_eq!(repo.fault_db().execute(sql, [record]).unwrap(), 1);
        for (root, before) in [(&repo.root, &keys[0]), (&peer, &keys[1])] {
            let t = tree(&repo, root, &format!("{n}-{}", root == &peer));
            assert_eq!(&t.keys(), before, "{record}");
            t.proven();
            t.j.retire().unwrap();
        }
    }
    assert_eq!(runs(&repo), ran);
}

/// A module with a computed import leaves the walk without its graph. What the
/// walk names is no read all the same.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_walk_that_knows_of_a_gap_still_says_what_it_names() {
    let repo = chain();
    let mut own = tree(&repo, &repo.root, "own");
    assert!(touch(
        &mut own,
        "a1.mjs",
        &module(&[(2, Import), (4, Computed)], 1)
    ));
    assert_eq!(recorded(&repo), names(&["a4.mjs"]));
    assert!(touch(
        &mut own,
        "a1.mjs",
        &module(&[(2, Import), (5, Computed)], 2)
    ));
    assert_eq!(recorded(&repo), names(&["a4.mjs", "a5.mjs"]));
    for (n, name) in ["a2.mjs", "a5.mjs"].into_iter().enumerate() {
        assert!(touch(&mut own, name, &module(&[], 20 + n)), "{name}");
    }
    own.j.retire().unwrap();
}

/// What the row is for: the neighbour keeps its key, and runs nothing.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_new_import_here_is_no_input_of_the_test_in_another_worktree() {
    let repo = chain();
    let peer = repo.linked();
    let mut own = tree(&repo, &repo.root, "own");
    let mut other = tree(&repo, &peer, "other");
    let keys = other.keys();
    assert!(touch(
        &mut own,
        "a1.mjs",
        &module(&[(2, Import), (4, Import)], 1)
    ));
    assert_eq!(recorded(&repo), names(&[]));
    assert!(other.without_key().is_empty());
    let ran = runs(&repo);
    other.current();
    other.proven();
    assert_eq!((other.keys(), runs(&repo)), (keys.clone(), ran));
    assert!(!touch(&mut other, "a4.mjs", &module(&[], 9)));
    assert_eq!(other.keys(), keys);
    assert!(touch(&mut own, "a4.mjs", &module(&[], 9)));
    for t in [own, other] {
        t.j.retire().unwrap();
    }
}

/// An import in one worktree, and in the other one only its run tells it.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn each_worktree_learns_for_itself_what_its_own_walk_does_not_name() {
    for computed_first in [false, true] {
        let repo = chain();
        let peer = repo.linked();
        let mut own = tree(&repo, &repo.root, "own");
        let mut other = tree(&repo, &peer, "other");
        let mut edit = |computed: bool| {
            let (tree, by) = if computed {
                (&mut other, Run)
            } else {
                (&mut own, Import)
            };
            assert!(touch(tree, "a0.mjs", &module(&[(5, by)], 1)));
        };
        edit(computed_first);
        assert_eq!(recorded(&repo).contains("a5.mjs"), computed_first);
        edit(!computed_first);
        assert!(recorded(&repo).contains("a5.mjs"));
        for (n, t) in [&mut own, &mut other].into_iter().enumerate() {
            t.current();
            assert!(touch(t, "a5.mjs", &module(&[], 20 + n)), "{n}");
        }
        for t in [own, other] {
            t.j.retire().unwrap();
        }
    }
}

/// Two levels below the test a helper no longer imports `a2`.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_file_that_leaves_the_walk_is_an_input_for_as_long_as_a_run_reads_it() {
    let repo = chain();
    let mut own = tree(&repo, &repo.root, "own");
    assert_eq!(recorded(&repo), names(&[]));
    // Gone altogether: no input any more.
    assert!(touch(&mut own, "a1.mjs", &module(&[], 1)));
    assert!(!touch(&mut own, "a2.mjs", &module(&[], 1)));
    // Here only the run tells it.
    assert!(touch(&mut own, "a1.mjs", &module(&[(2, Run)], 1)));
    assert_eq!(recorded(&repo), names(&["a2.mjs"]));
    assert!(touch(&mut own, "a2.mjs", &module(&[], 2)));
    // An import again. The record does not forget, and the edit still counts.
    assert!(touch(&mut own, "a1.mjs", &module(&[(2, Import)], 1)));
    assert!(touch(&mut own, "a2.mjs", &module(&[], 3)));
    own.j.retire().unwrap();
}

/// One edit starts a run of two tests, and both load `a2` by a computed name.
/// The next one reaches only the first test, so the run goes on for the other.
/// It makes `a2` an import there: the walk of now names it, and the key that
/// the run was sent with does not.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_run_that_an_edit_overtakes_records_everything_it_read() {
    let test = |module: &str, name: &str| {
        format!(
            "import test from 'node:test';
import fs from 'node:fs';
import './{module}.mjs';
const at = (name) => new URL('./node_modules/' + name, import.meta.url);
test('works', async () => {{
  if (fs.existsSync(at('hold'))) fs.writeFileSync(at('{name}'), '');
  while (fs.existsSync(at('hold'))) await new Promise((r) => setTimeout(r, 5));
}});
"
        )
    };
    let repo = chain_with(|root| {
        fs::write(root.join(X), test("a0", "first")).unwrap();
        fs::write(root.join("1.test.mjs"), test("a5", "other")).unwrap();
        let a0 = module(&[(1, Import), (5, Import)], 0);
        fs::write(root.join("a0.mjs"), a0).unwrap();
        fs::write(root.join("a1.mjs"), module(&[], 0)).unwrap();
    });
    let mut own = tree(&repo, &repo.root, "own");
    let at = |name: &str| repo.root.join("node_modules").join(name);
    fs::write(at("hold"), "").unwrap();
    own.edit("a5.mjs", &module(&[(2, Run)], 1));
    drive(&mut own.j, |_| at("first").exists() && at("other").exists());
    own.edit("a1.mjs", &module(&[(2, Import)], 1));
    drive(&mut own.j, |j| {
        let files = j.engine().status().files;
        j.engine().control().ready && files.iter().all(|f| !f.key.is_empty())
    });
    assert!(!recorded(&repo).contains("a2.mjs"));
    fs::remove_file(at("hold")).unwrap();
    own.current();
    own.proven();
    assert!(recorded(&repo).contains("a2.mjs"));
    assert!(touch(&mut own, "a2.mjs", &module(&[], 1)));
    own.j.retire().unwrap();
}
