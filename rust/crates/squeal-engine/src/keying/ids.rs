//! Tables by a number that this process gave out itself: a path id, a name, an
//! address. One plan looks some million times into them, and nobody outside can
//! choose the numbers, so they need no hash that withstands an attack (032-1313).
use std::{
    collections::{HashMap, HashSet},
    hash::{BuildHasherDefault, Hasher},
};

#[derive(Clone, Default)]
pub(crate) struct Mix(u64);
pub(crate) type IdMap<K, V> = HashMap<K, V, BuildHasherDefault<Mix>>;
pub(crate) type IdSet<K> = HashSet<K, BuildHasherDefault<Mix>>;

impl Hasher for Mix {
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0 ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
    fn write_u32(&mut self, n: u32) {
        self.write_u64(n.into());
    }
    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(b.into());
        }
    }
    /// The table takes the lowest and the highest bits, and a product is mixed
    /// well only in the high ones.
    fn finish(&self) -> u64 {
        self.0.rotate_left(26)
    }
}

#[test]
fn numbers_in_a_row_and_addresses_fall_apart() {
    use std::hash::BuildHasher;
    let hash = BuildHasherDefault::<Mix>::default();
    for step in [1_u64, 2, 16, 48, 4096] {
        let of = |n: u64| hash.hash_one(0x7f12_3456_7000 + n * step);
        let places: HashSet<_> = (0..4096).map(|n| of(n) & 0xfff).collect();
        let tags: HashSet<_> = (0..4096).map(|n| of(n) >> 57).collect();
        assert!(places.len() > 2000, "{step}: {} places", places.len());
        assert_eq!(tags.len(), 128, "{step}");
    }
}
