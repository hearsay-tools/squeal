//! Maps of names that a look asks thousands of times, with a quicker hash than
//! the one of `std`. Only for what stays in memory. The order in them differs
//! each time, as in any other map, so nothing may depend on it.
//!
//! A `Path` as a key is taken apart to be hashed and compared. The names here are
//! all as `paths::validate` wants them, so their bytes say the same: an `OsString`
//! costs a fourth of it, the hash included.
use foldhash::fast::RandomState;

pub(crate) type Map<K, V> = std::collections::HashMap<K, V, RandomState>;
pub(crate) type Set<K> = std::collections::HashSet<K, RandomState>;
