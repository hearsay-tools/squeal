//! Byte sequences and hashes of every key, with no I/O (spec 032 D4).
//!
//! Each function reproduces a TypeScript one byte for byte, proven against
//! `test/contracts/keys/vectors.jsonl` (`tests/vectors.rs`). The three traps
//! of a port are explicit in [`js`]: UTF-16 code-unit order, JavaScript's
//! `\s`, and Node's f64 stat time. Reading files, `.git` and the clock is the
//! caller's: every input arrives as a value or a callback.

pub mod check_key;
pub mod digest;
pub mod environment;
pub mod failure;
pub mod files;
pub mod js;
pub mod js_number;
pub mod lint;
pub mod packages;
pub mod text_hash;
pub mod volatile;
pub mod walk;
