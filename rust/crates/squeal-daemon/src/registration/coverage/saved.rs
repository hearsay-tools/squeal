//! 032-1305. All worktrees of a clone save their records in one store. Each used
//! to judge its scores again at every save, also of a record that none of its
//! tests has the key of. So a save says which keys it had.
use crate::writer::Signal;
use std::{
    collections::{HashSet, VecDeque, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
};

/// So many keys are kept. Who has not looked for longer looks at the store.
const MOST: usize = 4096;

#[derive(Default)]
pub(crate) struct Saved(Mutex<Commits>);
#[derive(Default)]
struct Commits {
    count: u64,
    /// The last commit whose keys are no longer all kept.
    gone: u64,
    /// Each with its commit. Two keys with one hash only cost a judgement.
    keys: VecDeque<(u64, u64)>,
}
fn hash(key: &str) -> u64 {
    let mut hash = DefaultHasher::new();
    key.hash(&mut hash);
    hash.finish()
}

/// Of one job, told once it is committed.
struct Save {
    saved: Arc<Saved>,
    keys: Vec<u64>,
}
impl Signal for Save {
    fn committed(&self) {
        let mut all = self.saved.0.lock().unwrap();
        all.count += 1;
        let commit = all.count;
        all.keys.extend(self.keys.iter().map(|&key| (commit, key)));
        while all.keys.len() > MOST {
            all.gone = all.keys.pop_front().unwrap().0;
        }
    }
}
impl Saved {
    pub fn save<'a>(self: &Arc<Self>, keys: impl Iterator<Item = &'a str>) -> Arc<dyn Signal> {
        Arc::new(Save {
            saved: self.clone(),
            keys: keys.map(hash).collect(),
        })
    }
    pub fn count(&self) -> u64 {
        self.0.lock().unwrap().count
    }
    /// Whether a commit after `seen` has one of these keys, and the last commit.
    pub fn since<'a>(&self, seen: u64, mut keys: impl Iterator<Item = &'a str>) -> (bool, u64) {
        let (new, last) = {
            let all = self.0.lock().unwrap();
            if all.count == seen || all.gone > seen {
                return (all.count != seen, all.count);
            }
            let new = all.keys.iter().rev().take_while(|(at, _)| *at > seen);
            let new: HashSet<_> = new.map(|&(_, key)| key).collect();
            (new, all.count)
        };
        (keys.any(|key| new.contains(&hash(key))), last)
    }
}

#[test]
fn a_save_concerns_who_has_one_of_its_keys() {
    let saved = Arc::new(Saved::default());
    let save = |keys: &[&str]| saved.save(keys.iter().copied()).committed();
    let since = |seen, keys: &[&str]| saved.since(seen, keys.iter().copied());
    assert_eq!(since(0, &["a"]), (false, 0));
    save(&["a", "b"]);
    save(&["c"]);
    assert_eq!(since(0, &["x", "b"]), (true, 2));
    assert_eq!(since(1, &["x", "b"]), (false, 2));
    assert_eq!(since(1, &["c"]), (true, 2));
    assert_eq!(since(0, &[]), (false, 2));
    assert_eq!(saved.count(), 2);
}

#[test]
fn who_has_not_looked_for_long_looks_at_the_store() {
    let saved = Arc::new(Saved::default());
    for i in 0..=MOST {
        saved
            .save([format!("k{i}")].iter().map(|k| k.as_str()))
            .committed();
    }
    let last = MOST as u64 + 1;
    let mut none = || saved.since(0, ["x"].into_iter());
    assert_eq!(none(), (true, last), "the key of the first is not kept");
    assert_eq!(saved.since(1, ["x"].into_iter()), (false, last));
    assert_eq!(saved.since(1, ["k1"].into_iter()), (true, last));
}
