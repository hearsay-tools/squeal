//! 032-1031: a run that reads something new grows the list that all worktrees
//! share. The saves after it classify the files that moved, not all of them.
use super::fixture::*;
use crate::random::Random;
use squeal_daemon::{
    journal::Journal,
    results::{self, classified},
};
use squeal_engine::assembly::{FileStatus, Write};
use squeal_scheduler::Phase;
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};

const FILES: usize = 12;
const EDITS: usize = 40;

/// It loads `m<n>.mjs`, which only its run tells.
fn reads(n: usize) -> String {
    format!(
        "import test from 'node:test';
const load = 'imp' + 'ort(\"./m' + {n} + '.cjs\")';
test('loads', async () => {{ await eval(load); }});"
    )
}

/// It loads `none<n>/file.mjs`, and passes without it.
fn asks(n: usize) -> String {
    format!(
        "import test from 'node:test';
const load = 'imp' + 'ort(\"./none' + {n} + '/file.mjs\")';
test('asks', async () => {{ await eval(load).catch(() => 0); }});"
    )
}

struct Tree<'a> {
    repo: &'a Repo,
    root: &'a Path,
    j: Journal,
}

/// Each check of a test file: whether its file has a key, what the store says.
type States = BTreeMap<i64, (bool, String, Option<String>)>;

impl Tree<'_> {
    fn id(&self) -> String {
        self.j.engine().worktree().to_owned()
    }

    fn current(&mut self) {
        drive(&mut self.j, |j| {
            let files = j.engine().status().files;
            j.engine().control().ready && files.len() == FILES && files.iter().all(|f| f.current)
        });
    }

    /// Until it has no more runs to make. Did keys stand on the way?
    fn ends(&mut self) -> bool {
        let stood = std::cell::Cell::new(false);
        drive(&mut self.j, |j| {
            let e = j.engine();
            let kept = matches!(e.pending(), Some((_, Write::Kept(..))));
            stood.set(stood.get() || kept);
            let rests = |f: &FileStatus| f.phase == Some(Phase::Unknown);
            let ended = e.pending().is_none() && !e.control().running;
            ended && e.control().ready && e.status().files.iter().all(|f| f.current || rests(f))
        });
        stood.get()
    }

    /// After three edits during three runs in a row a file rests for a time
    /// (032-585), and the clock of these tests stands still.
    fn rested(&mut self) {
        self.ends();
        // This step starts the rest, which is over at the next one.
        self.j.engine_mut().step(1, 1000).unwrap();
        drive_at(&mut self.j, 1_000_000, |j| {
            j.engine().control().ready && j.engine().status().files.iter().all(|f| f.current)
        });
    }

    /// Writes a file that is an input here. The files that lost their key.
    fn edit(&mut self, name: &str, text: &str) -> Vec<String> {
        fs::write(self.root.join(name), text).unwrap();
        self.j.sync_shared().unwrap();
        assert!(!self.j.engine_mut().confirm_inputs(1000).unwrap());
        assert!(commit(&mut self.j).is_empty());
        self.without_key()
    }

    fn keys(&self) -> BTreeMap<String, String> {
        let files = self.j.engine().status().files.into_iter();
        files.map(|f| (f.file.path, f.key)).collect()
    }

    fn without_key(&self) -> Vec<String> {
        self.repo.read(|tx| {
            let sql = "SELECT path FROM test_file_keys
                WHERE worktree_id=? AND key IS NULL ORDER BY path";
            let mut rows = tx.prepare(sql)?;
            rows.query_map([self.id()], |r| r.get(0))?.collect()
        })
    }

    /// The list of each file that a reader in this worktree trusts, as a
    /// question about a source file finds its tests.
    fn lists(&self) -> BTreeMap<String, String> {
        self.repo.read(|tx| {
            let sql = "SELECT t.path,t.closure_paths FROM test_files t
                JOIN test_file_keys own USING(project,path)
                LEFT JOIN main.test_file_keys k ON k.worktree_id=t.updated_by
                    AND k.project=t.project AND k.path=t.path
                WHERE own.worktree_id=?1 AND (t.updated_by=?1 OR k.key=own.key)";
            let mut rows = tx.prepare(sql)?;
            rows.query_map([self.id()], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        })
    }

    /// Its lists name what those of a start do that knows all reads.
    fn listed(&self, before: &BTreeMap<String, String>) {
        let now = self.lists();
        assert_eq!(now.len(), FILES);
        assert!(before.iter().all(|(file, list)| now[file] == *list));
    }

    /// The files that all saves up to a current worktree classified.
    fn turn(&mut self, n: usize) -> usize {
        let before = classified(&self.id());
        assert_eq!(self.edit("x.test.mjs", &reads(n)), ["x.test.mjs"]);
        self.current();
        let files = classified(&self.id()) - before;
        self.proven();
        files
    }

    fn states(tx: &rusqlite::Transaction<'_>, id: &str) -> rusqlite::Result<States> {
        let sql = "SELECT s.check_id,k.key IS NOT NULL,s.validity,s.pending_phase
            FROM known_states s JOIN checks c ON c.id=s.check_id
            JOIN test_file_keys k ON k.worktree_id=s.worktree_id
                AND k.project=c.project AND k.path=c.test_path
            WHERE s.worktree_id=?";
        let mut rows = tx.prepare(sql)?;
        rows.query_map([id], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))?
            .collect()
    }

    /// The states are what a look at every file makes of them. A file without
    /// a key can say less of its demand, but never that a result is current.
    fn proven(&self) {
        let id = self.id();
        // A copy: the daemon would see the write of another connection.
        let tmp = tempfile::tempdir().unwrap();
        // The copy may not lie behind a link either, as macOS's `/var` is one.
        let copy = tmp.path().canonicalize().unwrap().join("copy.sqlite");
        let into = "VACUUM INTO ?";
        let db = self.repo.fault_db();
        db.execute(into, [copy.to_str().unwrap()]).unwrap();
        let mut db = rusqlite::Connection::open(copy).unwrap();
        // As every reader: what a new file made unproven is hidden (032-1256).
        squeal_store::withdrawn::hide(&db, false).unwrap();
        let tx = db.transaction().unwrap();
        let kept = Self::states(&tx, &id).unwrap();
        results::reclassify(&tx, &id, &[]).unwrap();
        let whole = Self::states(&tx, &id).unwrap();
        tx.rollback().unwrap();
        assert_eq!(kept.len(), whole.len());
        for (check, kept) in kept {
            if kept.0 {
                assert_eq!(kept, whole[&check], "{check}");
            } else {
                assert_ne!(kept.1, "current", "{check}");
            }
        }
    }
}

fn repo() -> Repo {
    repo_with(|_| {})
}

fn repo_with(more: impl FnOnce(&Path)) -> Repo {
    Repo::init(|root| {
        let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let policy = format!(
            r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},
              "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
              "coverage":{{"enabled":false}}}}"#
        );
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        fs::write(root.join("x.test.mjs"), reads(0)).unwrap();
        for i in 1..FILES {
            fs::write(root.join(format!("{i}.test.mjs")), PASS).unwrap();
        }
        for i in 0..9 {
            fs::write(root.join(format!("m{i}.cjs")), "module.exports = 1;").unwrap();
        }
        more(root);
    })
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_run_with_new_reads_has_only_its_own_file_classified() {
    let repo = repo();
    let mut own = Tree {
        repo: &repo,
        root: &repo.root,
        j: repo.start("own"),
    };
    own.current();
    for n in 1..5 {
        // One when its key goes, one when it names the new input.
        assert_eq!(own.turn(n), 2, "{n}");
    }
    own.j.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn worktrees_that_take_turns_with_new_reads_do_not_check_every_file() {
    let repo = repo();
    let peer = repo.linked();
    let worktrees = [(&repo.root, "own"), (&peer, "other")];
    let mut trees = worktrees.map(|(root, name)| {
        let j = repo.at(root, name);
        let mut tree = Tree {
            repo: &repo,
            root,
            j,
        };
        tree.current();
        tree
    });
    for n in 1..7 {
        let (turn, other) = (n % 2, 1 - n % 2);
        // The file of the other one has new inputs, so it has no key now.
        assert_eq!(trees[turn].turn(n), 2, "{n}");
        trees[other].proven();
        assert_eq!(trees[other].without_key(), ["x.test.mjs"], "{n}");
        // Its old pass comes back with a key that names the new input.
        trees[other].current();
        trees[other].proven();
    }
    // What one worktree read is an input in the other one as well.
    assert_eq!(
        trees[0].edit("m5.cjs", "module.exports = 2;"),
        ["x.test.mjs"]
    );
    trees[0].proven();
    for tree in trees {
        tree.j.retire().unwrap();
    }
}

/// Any order of saves, also one that a growth of the other worktree overtakes.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn no_order_of_two_worktrees_saves_leaves_a_state_that_a_whole_look_changes() {
    orders(1031, false);
}

/// The same with reads of names that are nowhere, or come later (032-1220).
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn no_order_of_saves_and_missing_names_leaves_another_state_or_key() {
    orders(1220, true);
}

fn orders(seed: u64, missing: bool) {
    let repo = repo();
    let peer = repo.linked();
    let worktrees = [(&repo.root, "own"), (&peer, "other")];
    let mut trees = worktrees.map(|(root, name)| Tree {
        repo: &repo,
        root,
        j: repo.at(root, name),
    });
    for tree in &mut trees {
        tree.current();
    }
    let mut r = Random::seeded(seed);
    let (mut edits, mut saves, mut narrow, mut kept) = (0, 0, 0, 0);
    let (mut ran, mut undo) = (None, None);
    let start = Instant::now();
    while edits < EDITS {
        assert!(start.elapsed() < Duration::from_secs(60));
        // Also just after a run: the list then grows with the save of the edit.
        let at = ran.take().unwrap_or_else(|| (r.below(2), r.below(8) == 0));
        if missing && at.1 && r.below(2) == 0 {
            // The runs of one end, and the other takes their news with nothing
            // else under way.
            let first = r.below(2);
            for tree in [first, 1 - first] {
                kept += usize::from(trees[tree].ends());
            }
        }
        let tree = &mut trees[at.0];
        if at.1 && tree.j.engine().pending().is_none() {
            let (name, text) = match r.below(4) {
                0 => (
                    format!("m{}.cjs", r.below(4)),
                    format!("module.exports = {edits};"),
                ),
                1 if missing => (format!("none{}/file.mjs", r.below(12)), format!("{edits}")),
                _ => {
                    let name = r.of(&["x.test.mjs", "1.test.mjs", "2.test.mjs"]);
                    let text = match missing && r.below(4) != 0 {
                        true => asks(r.below(12)),
                        false => reads(r.below(4)),
                    };
                    (name.into(), text)
                }
            };
            let path = tree.root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let old = fs::read_to_string(&path).unwrap_or_default();
            fs::write(&path, text).unwrap();
            tree.j.engine_mut().reconcile();
            edits += 1;
            // Taken back before it ran, its last result is current again.
            undo = (r.below(2) == 0).then_some((at.0, path, old));
        } else if tree.j.engine().pending().is_none()
            && let Some((_, path, old)) = undo.take_if(|(of, ..)| *of == at.0 && r.below(2) == 0)
        {
            fs::write(path, old).unwrap();
            tree.j.engine_mut().reconcile();
        }
        // A save can wait here while the other one commits.
        for _ in 0..r.below(8) {
            if tree.j.engine().pending().is_none() {
                tree.j.sync_shared().unwrap();
                tree.j.engine_mut().step(1, 1000).unwrap();
            }
            thread::sleep(Duration::from_millis(1));
        }
        let before = classified(&tree.id());
        if tree.j.engine().pending().is_some() && r.below(2) == 0 {
            if matches!(tree.j.engine().pending(), Some((_, Write::Results(_)))) {
                ran = Some((at.0, r.below(2) == 0));
            }
            kept += usize::from(matches!(
                tree.j.engine().pending(),
                Some((_, Write::Kept(..)))
            ));
            commit(&mut tree.j);
            saves += 1;
            narrow += usize::from(classified(&tree.id()) - before < FILES);
            trees.iter().for_each(Tree::proven);
        }
    }
    eprintln!("{saves} saves, {narrow} narrow, {kept} of keys that stood");
    assert!((kept > 0) == missing, "{kept}");
    for tree in &mut trees {
        tree.rested();
        tree.proven();
    }
    let mut trees = trees.into_iter();
    let (own, other) = (trees.next().unwrap(), trees.next().unwrap());
    // Each has all news of the other, and then says what a restart does.
    for (mut tree, name) in [(own, "own again"), (other, "other again")] {
        // The clock of `rested`.
        drive_at(&mut tree.j, 2_000_000, |j| {
            j.engine().control().ready && j.engine().status().files.iter().all(|f| f.current)
        });
        let (keys, lists) = (tree.keys(), tree.lists());
        tree.j.retire().unwrap();
        tree.j = repo.at(tree.root, name);
        tree.current();
        tree.proven();
        assert_eq!(tree.keys(), keys);
        tree.listed(&lists);
        tree.j.retire().unwrap();
    }
}
mod absent;
mod closure;
mod first;
mod kept;
mod left;
mod missing;
mod nowhere;
mod peer;
mod sessions;
mod unnumbered;
mod withdrawn;
