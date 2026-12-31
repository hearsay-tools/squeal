//! Worktrees that start together share the counts of a file (032-1314).
use super::reads::rows_of;
use rusqlite::{Error, Result, Transaction};
use squeal_code_pass::{pass::*, store::Store};
use squeal_keys::files::ObjectFormat::Sha1;
use std::{
    collections::HashSet,
    sync::{Condvar, Mutex},
    thread,
};

const FILES: usize = 1600;
const PART: usize = 32;
type Look<'a> = &'a mut dyn FnMut(&Transaction<'_>) -> Result<()>;

fn text(n: usize) -> String {
    match n % 5 {
        0 => format!("export const n{n} = {n}\n"),
        1 => format!("function broken{n}( {{\n"),
        _ => format!("function f{n}(x) {{ return x && {n} || x }}\nfunction g() {{}}\n"),
    }
}
fn policy() -> Policy {
    Policy {
        threshold: 1,
        ..Policy::default()
    }
}
fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    (dir, db)
}
/// Also what it tells of its first count.
fn all_of(db: &Store, w: &str) -> Vec<String> {
    let mut rows = rows_of(db, w);
    rows.extend(db.meta(&format!("recount:{w}")).unwrap());
    rows
}
fn worktree(w: &str) -> Pass {
    let mut pass = Pass::new(w, Sha1);
    pass.part_files = PART / 4;
    for n in 0..FILES {
        let source = Source::bytes(text(n).as_bytes(), Sha1);
        pass.update(&format!("{n}.ts"), Some(source), 0);
    }
    pass
}
fn bytes(path: &str) -> Read {
    let n = path.split('.').next().unwrap().parse().unwrap();
    Read::Bytes(text(n).into_bytes())
}
/// How a worktree is counted that has the clone for itself.
fn alone() -> Vec<String> {
    let (_dir, db) = store();
    worktree("w")
        .run(&db, &policy(), 0, 0, bytes)
        .unwrap()
        .unwrap();
    let rows = all_of(&db, "w");
    assert!(rows.iter().any(|r| r.contains(" fail ")));
    assert!(rows.iter().any(|r| r.contains("\"reason\":\"first\"")));
    rows
}
/// One pass up to its publication. The files that it read, and what it made.
fn compute(db: &Mutex<Store>, tree: &mut Pass, shelf: &mut dyn Shelf) -> (usize, Result<Batch>) {
    let policy = policy();
    let cursor = {
        let db = db.lock().unwrap();
        let tx = db.connection().unchecked_transaction().unwrap();
        tree.read(&tx).unwrap()
    };
    let plan = tree.plan(cursor, &policy, 0, 0).unwrap();
    let snapshot = {
        let db = db.lock().unwrap();
        let tx = db.connection().unchecked_transaction().unwrap();
        plan.read(&tx).unwrap()
    };
    let mut read = HashSet::new();
    let batch = snapshot.compute(
        |path| {
            assert!(read.insert(path.to_owned()), "{path} twice");
            bytes(path)
        },
        shelf,
    );
    (read.len(), batch.map(Option::unwrap))
}
fn publish(db: &Mutex<Store>, tree: &mut Pass, batch: &Batch) {
    let db = db.lock().unwrap();
    let tx = db.connection().unchecked_transaction().unwrap();
    batch.apply(&tx).unwrap();
    tx.commit().unwrap();
    tree.ack(batch);
}

/// Before a look and before the next count, each waits until all are there.
struct Step {
    /// Who still counts, who waits, and how often all were there.
    all: Mutex<(usize, usize, usize)>,
    wake: Condvar,
}
impl Step {
    fn meet(&self) {
        let mut all = self.all.lock().unwrap();
        all.1 += 1;
        let round = all.2;
        self.go(&mut all);
        while all.2 == round {
            all = self.wake.wait(all).unwrap();
        }
    }
    fn leave(&self) {
        let mut all = self.all.lock().unwrap();
        all.0 -= 1;
        self.go(&mut all);
    }
    fn go(&self, all: &mut (usize, usize, usize)) {
        if all.1 == all.0 {
            (all.1, all.2) = (0, all.2 + 1);
            self.wake.notify_all();
        }
    }
}
struct InStep<'a>(&'a Mutex<Store>, &'a Step);
impl Shelf for InStep<'_> {
    fn read(&mut self, look: Look<'_>) -> Result<()> {
        self.1.meet();
        let done = (&*self.0.lock().unwrap()).read(look);
        self.1.meet();
        done
    }
    fn write(&mut self, counts: Shelved) -> Result<()> {
        (&*self.0.lock().unwrap()).write(counts)
    }
}

/// The worst case: all begin each part at the same moment.
#[test]
fn four_worktrees_in_step_count_most_files_once() {
    let expected = alone();
    let (_dir, db) = store();
    let db = Mutex::new(db);
    let names = ["a", "b", "c", "w"];
    let step = Step {
        all: Mutex::new((names.len(), 0, 0)),
        wake: Condvar::new(),
    };
    let reads: Vec<usize> = thread::scope(|s| {
        let each = names.map(|w| {
            let (db, step) = (&db, &step);
            s.spawn(move || {
                let mut tree = worktree(w);
                let (reads, batch) = compute(db, &mut tree, &mut InStep(db, step));
                step.leave();
                let batch = batch.unwrap();
                assert_eq!(batch.report().counted, FILES);
                publish(db, &mut tree, &batch);
                reads
            })
        });
        each.map(|t| t.join().unwrap()).to_vec()
    });
    let all: usize = reads.iter().sum();
    assert!((FILES..FILES * 3 / 2).contains(&all), "{reads:?}");
    let db = db.into_inner().unwrap();
    for w in names {
        assert_eq!(all_of(&db, w), expected, "{w}");
    }
}

/// Ends the pass at its look number `cut`, as when an edit replaces it.
/// `before` runs before each look.
struct Cut<'a, F> {
    db: &'a Mutex<Store>,
    looks: usize,
    cut: usize,
    before: F,
}
impl<F: FnMut(usize, &Store)> Shelf for Cut<'_, F> {
    fn read(&mut self, look: Look<'_>) -> Result<()> {
        if self.looks == self.cut {
            return Err(Error::InvalidQuery);
        }
        let db = self.db.lock().unwrap();
        (self.before)(self.looks, &db);
        self.looks += 1;
        (&*db).read(look)
    }
    fn write(&mut self, counts: Shelved) -> Result<()> {
        (&*self.db.lock().unwrap()).write(counts)
    }
}
fn cut<F: FnMut(usize, &Store)>(db: &Mutex<Store>, cut: usize, before: F) -> Cut<'_, F> {
    Cut {
        db,
        looks: 0,
        cut,
        before,
    }
}

#[test]
fn a_pass_that_was_replaced_leaves_its_counts_to_the_next() {
    let (_dir, db) = store();
    let db = Mutex::new(db);
    let mut tree = worktree("w");
    let mut left = FILES;
    for parts in [3, 1, 2] {
        // The parts of before are looked at again, in the same order.
        let (read, ended) = compute(&db, &mut tree, &mut cut(&db, parts, |_, _| ()));
        assert!(ended.is_err());
        assert_eq!(read, parts * PART);
        left -= read;
    }
    let mut whole = cut(&db, usize::MAX, |_, _| ());
    let (read, batch) = compute(&db, &mut tree, &mut whole);
    let batch = batch.unwrap();
    assert_eq!((read, batch.report().counted), (left, left));
    publish(&db, &mut tree, &batch);
    assert_eq!(all_of(&db.into_inner().unwrap(), "w"), alone());
}

/// The next pass finds every count. It still tells of a first count, as the
/// pass that made them would have.
#[test]
fn a_pass_that_was_replaced_before_its_publication_is_a_first_count_still() {
    let (_dir, db) = store();
    let db = Mutex::new(db);
    let mut tree = worktree("w");
    for expected in [FILES, 0] {
        let mut whole = cut(&db, usize::MAX, |_, _| ());
        let (read, batch) = compute(&db, &mut tree, &mut whole);
        let batch = batch.unwrap();
        assert_eq!((read, batch.report().counted), (expected, expected));
        if read == 0 {
            publish(&db, &mut tree, &batch);
        }
    }
    assert_eq!(all_of(&db.into_inner().unwrap(), "w"), alone());
}

/// A peer counts all of them during the first part. Its counts can be gone
/// before they are read, or be of another counter.
#[test]
fn what_another_worktree_counted_meanwhile_is_taken_if_it_can_be() {
    let expected = alone();
    let walk = FILES / PART;
    let older = "UPDATE counts SET counter_version=counter_version-1";
    for (at, change, reads) in [
        (walk, "SELECT 1", PART),
        (walk, "DELETE FROM counts", FILES),
        (1, older, FILES),
    ] {
        let (_dir, db) = store();
        let db = Mutex::new(db);
        let mut tree = worktree("w");
        let mut shelf = cut(&db, usize::MAX, |look, db: &Store| {
            if look == 1 {
                let mut peer = worktree("peer");
                peer.run(db, &policy(), 0, 0, bytes).unwrap().unwrap();
            }
            if look == at {
                db.connection().execute_batch(change).unwrap();
            }
        });
        let (read, batch) = compute(&db, &mut tree, &mut shelf);
        let batch = batch.unwrap();
        assert_eq!((read, batch.report().counted), (reads, FILES), "{change}");
        publish(&db, &mut tree, &batch);
        assert_eq!(all_of(&db.into_inner().unwrap(), "w"), expected, "{change}");
    }
}
