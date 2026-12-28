//! 032-1031: an edit beside lazy imports withdraws the keys of the tests that
//! it reaches, and no others. So whatever has a key in the store all that time
//! has to be true. A plain run of each test file says what is.
use super::fixture::*;
use squeal_daemon::journal::{self, Journal};
use squeal_engine::assembly::Write;
use std::{collections::BTreeMap, fs, path::Path, process::Command};

const FILES: usize = 12;
const DEEP: &str = "own/deep.mjs";

/// Each test reaches a module with an `import()`. Only `0` and `1` can load
/// `own/page.mjs`, which imports `own/deep.mjs`. Only `0` does and looks at it.
fn repo() -> Repo {
    Repo::init(|root| {
        let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let policy = format!(
            r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},
              "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
              "coverage":{{"enabled":false}}}}"#
        );
        let write = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
        write("squeal.config.json", &policy);
        write(".gitignore", "node_modules/\n");
        for dir in ["node_modules", "own"] {
            fs::create_dir(root.join(dir)).unwrap();
        }
        write("routes.mjs", "export const page=()=>import('./rare.mjs');");
        write("rare.mjs", "export default 1;");
        write("own/page.mjs", "export {default} from './deep.mjs';");
        write(DEEP, "export default 1;");
        for n in 0..FILES {
            let body = match n {
                0 => "if((await import('./own/page.mjs')).default!==1)throw Error('wrong');",
                1 => "()=>import('./own/page.mjs');",
                _ => "",
            };
            let name = if n == 0 { "x".into() } else { n.to_string() };
            write(
                &format!("{name}.test.mjs"),
                &format!(
                    "import test from 'node:test';import v from './v{n}.mjs';import './routes.mjs';
test('works',async()=>{{{body}if(v!==1)throw Error('v');}});"
                ),
            );
            write(&format!("v{n}.mjs"), "export default 1;");
        }
    })
}

/// Whether each test file passes when Node alone runs it.
fn plain(root: &Path) -> BTreeMap<String, bool> {
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let names = fs::read_dir(root).unwrap();
    let names = names.map(|e| e.unwrap().file_name().into_string().unwrap());
    let files = names.filter(|n| n.ends_with(".test.mjs"));
    let files: Vec<_> = files.collect();
    let run = |name: &str| {
        let mut node = Command::new(&node);
        let run = node.current_dir(root).env_remove("NODE_TEST_CONTEXT");
        run.arg("--test").arg(name).output().unwrap().status
    };
    let mut passes = BTreeMap::new();
    for some in files.chunks(4) {
        std::thread::scope(|s| {
            let runs = some.iter().map(|n| (n, s.spawn(|| run(n).success())));
            for (name, run) in runs.collect::<Vec<_>>() {
                passes.insert(name.clone(), run.join().unwrap());
            }
        });
    }
    passes
}

struct Tree<'a> {
    repo: &'a Repo,
    root: &'a Path,
    j: Journal,
}
impl Tree<'_> {
    fn id(&self) -> String {
        self.j.engine().worktree().to_owned()
    }
    fn write(&self, name: &str, text: &str) {
        fs::write(self.root.join(name), text).unwrap();
    }
    /// The files whose keys the save of this pass took.
    fn withdraw(&mut self) -> Vec<String> {
        self.j.sync_shared().unwrap();
        assert!(!self.j.engine_mut().confirm_inputs(1000).unwrap());
        assert!(matches!(
            self.j.engine().pending(),
            Some((_, Write::Revision(_)))
        ));
        assert!(commit(&mut self.j).is_empty());
        self.repo.read(|tx| {
            let sql = "SELECT path FROM test_file_keys
                WHERE worktree_id=? AND key IS NULL ORDER BY path";
            let mut rows = tx.prepare(sql)?;
            rows.query_map([self.id()], |r| r.get(0))?.collect()
        })
    }
    /// What the store calls current: whether the file loads and its tests pass.
    fn stored(&self) -> BTreeMap<String, bool> {
        self.repo.read(|tx| {
            let sql = "SELECT c.test_path,min(s.outcome='pass') FROM known_states s
                JOIN checks c ON c.id=s.check_id
                WHERE s.worktree_id=? AND s.validity='current' GROUP BY c.test_path";
            let mut rows = tx.prepare(sql)?;
            rows.query_map([self.id()], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        })
    }
    /// Nothing that is current says other than a plain run.
    fn honest(&self, plain: &BTreeMap<String, bool>, when: &str) {
        for (file, passes) in self.stored() {
            assert_eq!(passes, plain[&file], "{file} {when}");
        }
    }
    /// Up to a current worktree, and true at each save on the way.
    fn current(&mut self, plain: &BTreeMap<String, bool>, when: &str) {
        let start = std::time::Instant::now();
        loop {
            assert!(
                start.elapsed().as_secs() < 20,
                "{:?}",
                self.j.engine().status()
            );
            let files = self.j.engine().status().files;
            if self.j.engine().pending().is_some() {
                commit(&mut self.j);
                self.honest(plain, when);
            } else if self.j.engine().control().ready
                && files.len() == FILES
                && files.iter().all(|f| f.current)
            {
                break;
            } else {
                self.j.sync_shared().unwrap();
                self.j.engine_mut().step_granted(1, 1000).unwrap();
            }
        }
        assert_eq!(&self.stored(), plain, "{when}");
    }
}

fn all_pass() -> BTreeMap<String, bool> {
    let name = |n: usize| if n == 0 { "x".into() } else { n.to_string() };
    let names = (0..FILES).map(name);
    names.map(|n| (format!("{n}.test.mjs"), true)).collect()
}

/// Two worktrees have the same keys. Two steps behind the `import()` of two
/// tests a file changes in one of them, and the pass of the other one stands.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn an_edit_two_steps_behind_a_lazy_import_takes_its_tests_here_only() {
    let repo = repo();
    let peer = repo.linked();
    let worktrees = [(&repo.root, "own"), (&peer, "other")];
    let mut trees = worktrees.map(|(root, name)| Tree {
        repo: &repo,
        root,
        j: repo.at(root, name),
    });
    let pass = plain(&repo.root);
    assert_eq!(pass, all_pass());
    for tree in &mut trees {
        tree.current(&pass, "at the start");
    }
    let [own, other] = &mut trees;
    // Another file first: only its own test has no key meanwhile.
    own.write("v5.mjs", "export default 1;//");
    assert_eq!(own.withdraw(), ["5.test.mjs"]);
    own.current(&pass, "beside the lazy import");

    own.write(DEEP, "export default 2;");
    let failed = plain(own.root);
    assert!(!failed["x.test.mjs"] && failed["1.test.mjs"]);
    assert_eq!(own.withdraw(), ["1.test.mjs", "x.test.mjs"]);
    own.honest(&failed, "without its key");
    assert_eq!(other.stored(), pass);
    own.current(&failed, "after the edit");
    other.current(&pass, "beside the other worktree");

    // And back: the pass of the other worktree is the one of this key.
    own.write(DEEP, "export default 1;");
    assert_eq!(own.withdraw(), ["1.test.mjs", "x.test.mjs"]);
    own.current(&pass, "after the way back");
    for tree in trees {
        tree.j.retire().unwrap();
    }
}

/// A part of the keys is withdrawn. Before the list is saved a second edit
/// comes, or the daemon is killed, or both, also with the edit after the kill.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn no_old_pass_is_current_after_a_stop_or_an_edit_between_the_two_saves() {
    for (first, second, killed) in [
        ("v5.mjs", Some(DEEP), false),
        (DEEP, Some("v5.mjs"), false),
        ("v5.mjs", None, true),
        (DEEP, None, true),
        ("v5.mjs", Some(DEEP), true),
        (DEEP, Some("v5.mjs"), true),
    ] {
        let when = format!("{first}, then {second:?}, killed: {killed}");
        let repo = repo();
        let mut tree = Tree {
            repo: &repo,
            root: &repo.root,
            j: repo.start("own"),
        };
        tree.current(&all_pass(), &when);
        tree.write(first, "export default 2;");
        assert!(tree.withdraw().len() < 3, "{when}");
        tree.honest(&plain(tree.root), &when);
        let id = tree.id();
        let live = if killed {
            drop(tree.j);
            journal::fence(&repo.writer, &id).unwrap();
            None
        } else {
            // Into the listing, whose look at the disk has to find the edit.
            tree.j.engine_mut().step_granted(1, 1000).unwrap();
            assert!(!tree.j.engine().control().ready);
            Some(tree.j)
        };
        if let Some(second) = second {
            fs::write(repo.root.join(second), "export default 2;").unwrap();
        }
        let truth = plain(&repo.root);
        let mut tree = Tree {
            repo: &repo,
            root: &repo.root,
            j: live.unwrap_or_else(|| repo.start("again")),
        };
        // The first save after the second edit knows of it.
        while tree.j.engine().pending().is_none() {
            tree.j.sync_shared().unwrap();
            tree.j.engine_mut().step_granted(1, 1000).unwrap();
        }
        tree.current(&truth, &when);
        assert!(truth.values().any(|passes| !passes), "{when}");
        tree.j.retire().unwrap();
    }
}
