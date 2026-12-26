//! What a run of the Rust daemon records of each set of results it stores, in
//! its own row: `sets`, beside the file's name in `runs.test_files` (032-655).

/// In the header of an export, true: each set in it is whole. A clean-up can
/// take one row of a stored set, such as its failure. An export without the
/// field did not look, so nothing of it counts without a run (032-719).
pub const WHOLE_SETS: &str = "wholeSets";

/// Of a set at its key: the kind, the name (none for the file's own row) and
/// the outcome of each check, in the order of its rows.
pub fn digest<N: AsRef<str>>(
    key: &str,
    rows: impl IntoIterator<Item = (impl AsRef<str>, Option<N>, impl AsRef<str>)>,
) -> String {
    let mut text = Vec::new();
    let mut put = |part: &str| {
        text.extend((part.len() as u64).to_le_bytes());
        text.extend(part.as_bytes());
    };
    put(key);
    for (kind, name, outcome) in rows {
        put(kind.as_ref());
        if let Some(name) = &name {
            put(name.as_ref());
        }
        put(outcome.as_ref());
    }
    squeal_keys::digest::hex(&squeal_keys::digest::sha256(&[&text])[..16])
}
