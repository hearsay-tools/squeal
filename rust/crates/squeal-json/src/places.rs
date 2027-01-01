//! Where the names of a large [`Object`](crate::Object) are, without a second copy of them.

use crate::{JsString, Value};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::OnceLock,
};

const FREE: u32 = u32::MAX;

/// Places in the object's list by the hash of their names. The next free slot takes a name whose
/// slot is taken. At least half of the slots are free.
#[derive(Default)]
pub(crate) struct Places(OnceLock<Vec<u32>>);

/// Many objects are only read through, or copied for that. So a copy has no table yet.
impl Clone for Places {
    fn clone(&self) -> Self {
        Self::default()
    }
}

pub(crate) fn hash(key: &str) -> usize {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish() as usize
}
/// The same for a string that `as_str` can read. Any other equals no such string.
pub(crate) fn hash_js(key: &JsString) -> usize {
    if let Some(key) = key.as_str() {
        return hash(key);
    }
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish() as usize
}

fn put(slots: &mut [u32], hash: usize, place: usize) {
    let last = slots.len() - 1;
    let mut slot = hash & last;
    while slots[slot] != FREE {
        slot = (slot + 1) & last;
    }
    slots[slot] = u32::try_from(place).expect("an object of fewer than 2^32 names");
}
fn table(entries: &[(JsString, Value)]) -> Vec<u32> {
    // Room for as many again before the next table.
    let mut slots = vec![FREE; (entries.len() * 4).next_power_of_two()];
    for (place, (key, _)) in entries.iter().enumerate() {
        put(&mut slots, hash_js(key), place);
    }
    slots
}

impl Places {
    /// The place of the name with this hash that `is` the one.
    pub fn find(
        &self,
        entries: &[(JsString, Value)],
        hash: usize,
        is: impl Fn(&JsString) -> bool,
    ) -> Option<usize> {
        let slots = self.0.get_or_init(|| table(entries));
        let last = slots.len() - 1;
        let mut slot = hash & last;
        while slots[slot] != FREE {
            #[cfg(test)]
            COMPARED.set(COMPARED.get() + 1);
            let place = slots[slot] as usize;
            if is(&entries[place].0) {
                return Some(place);
            }
            slot = (slot + 1) & last;
        }
        None
    }

    /// `entries` has one more name, at this place.
    pub fn inserted(&mut self, entries: &[(JsString, Value)], place: usize) {
        let Some(slots) = self.0.get_mut() else {
            return;
        };
        if entries.len() * 2 > slots.len() {
            *self = Self::default();
            return;
        }
        if place + 1 < entries.len() {
            for at in slots.iter_mut().filter(|at| **at != FREE) {
                *at += u32::from(*at as usize >= place);
            }
        }
        put(slots, hash_js(&entries[place].0), place);
    }
}

#[cfg(test)]
thread_local! {
    /// How many names `find` compared.
    pub(crate) static COMPARED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
