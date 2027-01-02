//! A graph of imports as the store has it, packed once for every worktree of the
//! clone that has the same one (032-1413). Packing 2,956 of them costs a worktree
//! more than 3 s of processor time at each start, and mostly they are the same.
use super::Packed;
use miniz_oxide::deflate::compress_to_vec;
use squeal_keys::walk::walk_hash;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
};

/// By the hash of the text that they were made from. An engine holds its own.
static ALL: Mutex<Packs> = Mutex::new(Packs {
    by_hash: None,
    look_at: FIRST,
});
/// So many are kept before the first look for those that nobody holds.
const FIRST: usize = 1024;

struct Packs {
    by_hash: Option<HashMap<String, Weak<Packed>>>,
    look_at: usize,
}

impl Packs {
    fn get(&mut self, hash: &str) -> Option<Arc<Packed>> {
        self.by_hash.as_ref()?.get(hash)?.upgrade()
    }
    fn put(&mut self, new: &Arc<Packed>) {
        let all = self.by_hash.get_or_insert_default();
        if all.len() >= self.look_at {
            all.retain(|_, pack| pack.strong_count() > 0);
            self.look_at = FIRST.max(all.len() * 2);
        }
        all.insert(new.hash.clone(), Arc::downgrade(new));
    }
}

/// The pack of this text. One of another worktree counts only if it was made
/// from the same bytes, and the hash is of all of them.
pub(super) fn pack(text: &[u8]) -> Arc<Packed> {
    let hash = walk_hash(text);
    if let Some(known) = ALL.lock().unwrap().get(&hash) {
        return known;
    }
    // Two at once can both make it. The first one stays.
    let bytes = compress_to_vec(text, 3);
    #[cfg(test)]
    MADE.set(MADE.get() + 1);
    let mut all = ALL.lock().unwrap();
    if let Some(known) = all.get(&hash) {
        return known;
    }
    let new = Arc::new(Packed { hash, bytes });
    all.put(&new);
    new
}

#[cfg(test)]
thread_local! {
    /// Graphs that this thread packed.
    static MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use miniz_oxide::inflate::decompress_to_vec;

    #[test]
    fn a_graph_of_two_worktrees_is_packed_once_and_only_if_it_is_the_same() {
        let text = br#"[["a.test.ts",["src/once.ts"],[]]]"#;
        let (one, two) = (pack(text), pack(text));
        assert!(Arc::ptr_eq(&one, &two));
        assert_eq!(MADE.take(), 1);
        assert_eq!(one.hash, walk_hash(text));
        // The same length, and one byte is another.
        let other = br#"[["a.test.ts",["src/0nce.ts"],[]]]"#;
        let three = pack(other);
        assert_eq!(MADE.take(), 1);
        assert_ne!(three.hash, one.hash);
        assert_eq!(decompress_to_vec(&one.bytes).unwrap(), text);
        assert_eq!(decompress_to_vec(&three.bytes).unwrap(), other);
        // Nobody holds it any more, so nothing keeps its bytes.
        let gone = Arc::downgrade(&one);
        drop((one, two));
        assert!(gone.upgrade().is_none());
        assert_eq!(pack(text).hash, walk_hash(text));
        assert_eq!(MADE.take(), 1);
    }

    #[test]
    fn what_nobody_holds_is_forgotten() {
        let mut all = Packs {
            by_hash: None,
            look_at: FIRST,
        };
        let new = |n: usize| {
            Arc::new(Packed {
                hash: n.to_string(),
                bytes: vec![],
            })
        };
        let held: Vec<_> = (0..10).map(new).collect();
        held.iter().for_each(|pack| all.put(pack));
        (10..5 * FIRST).for_each(|n| all.put(&new(n)));
        let kept = all.by_hash.as_ref().unwrap().len();
        assert!(kept <= FIRST, "{kept}");
        for pack in &held {
            assert!(Arc::ptr_eq(&all.get(&pack.hash).unwrap(), pack));
        }
    }
}
