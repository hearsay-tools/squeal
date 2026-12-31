use super::{Cursor, Record, invalid, key, put};
use rusqlite::{Result, Transaction};
use sha2::{Digest, Sha256};
use squeal_engine::{
    assembly::ExactInputs,
    revision::{Content, HeadState, Ledger},
};
use squeal_keys::digest::{hex, sha256_hex};

/// Capture while the engine still owns the pending inventory. Hash the
/// *engine's* complete present set, never assume that the DB is complete.
pub struct Inventory {
    base: Cursor,
    names: String,
    rows: [u8; 32],
}

impl Inventory {
    pub fn capture(base: &Cursor, ledger: &Ledger, inputs: ExactInputs) -> Result<Self> {
        let state = ledger
            .head()
            .ok_or_else(|| invalid("inventory before first ledger pass"))?;
        if inputs.worktree != base.id
            || inputs.revision != base.revision
            || ledger.number() != base.revision
            || base.head() != Some(&head(ledger, state)?)
        {
            return Err(invalid(format!(
                "foreign or stale inventory for {}",
                base.id
            )));
        }
        let mut names = String::new();
        for name in inputs.names {
            if ledger
                .paths()
                .lookup(&name)
                .is_none_or(|id| ledger.hash(id) == Content::Unknown)
            {
                return Err(invalid(format!(
                    "unverified exact input {} for {}",
                    hex(&name),
                    base.id
                )));
            }
            names.push_str(&hex(&name));
            names.push(',');
        }
        let present = || {
            digest(ledger.present().map(|id| {
                (
                    ledger.paths().resolve(id).unwrap(),
                    ledger.record(id).unwrap(),
                )
            }))
        };
        let rows = ledger.rows_digest(present);
        debug_assert_eq!(rows, present(), "the digest that the ledger kept");
        Ok(Self {
            base: base.clone(),
            names,
            rows,
        })
    }
}

/// Replace, never merge. This runs in the inventory transaction. A second
/// replacement at identical rows and revision still changes the stamp.
pub fn replace_exact(tx: &Transaction<'_>, inventory: &Inventory) -> Result<Cursor> {
    let base = &inventory.base;
    base.check(tx)?;
    let head = base.head().expect("validated at inventory capture");
    let next = base.advance(tx, base.revision, head)?;
    let proof = seal(&next, &inventory.rows, &inventory.names);
    put(
        tx,
        &key(&base.id, "exact"),
        &format!("{proof}:{}", inventory.names),
    )?;
    Ok(next)
}

pub(super) fn verify(
    cursor: &Cursor,
    rows: &[(Vec<u8>, Record)],
    value: &str,
) -> Option<ExactInputs> {
    cursor.head()?;
    let (proof, names) = value.split_once(':')?;
    let rows = digest(rows.iter().map(|(name, record)| (name.as_slice(), record)));
    if seal(cursor, &rows, names) != proof {
        return None;
    }
    let names = names
        .split_terminator(',')
        .map(unhex)
        .collect::<Option<_>>()?;
    Some(ExactInputs {
        worktree: cursor.id.clone(),
        revision: cursor.revision,
        names,
    })
}

fn seal(cursor: &Cursor, rows: &[u8; 32], names: &str) -> String {
    sha256_hex(&[
        b"ledger/1",
        cursor.id.as_bytes(),
        &cursor.revision.to_be_bytes(),
        cursor.stamp.as_ref().unwrap().as_bytes(),
        rows,
        names.as_bytes(),
    ])
}

fn field(h: &mut Sha256, bytes: &[u8]) {
    h.update((bytes.len() as u64).to_be_bytes());
    h.update(bytes);
}

// No path ids or process-local hash iteration order in the digest. Sort
// references only. SQLite can return an integral REAL -0 as +0.
fn digest<'a>(rows: impl Iterator<Item = (&'a [u8], &'a Record)>) -> [u8; 32] {
    let mut rows: Vec<_> = rows.collect();
    rows.sort_unstable_by_key(|r| r.0);
    let mut h = Sha256::new();
    for (name, record) in rows {
        field(&mut h, name);
        let s = record.stat;
        h.update((s.mtime_ms + 0.0).to_be_bytes());
        h.update((s.ctime_ms + 0.0).to_be_bytes());
        h.update(s.size.to_be_bytes());
        h.update(s.inode.to_be_bytes());
        field(&mut h, record.hash.as_bytes());
    }
    h.finalize().into()
}

pub(super) fn head(ledger: &Ledger, state: &HeadState) -> Result<String> {
    let mut h = Sha256::new();
    h.update([
        state.head.is_some() as u8,
        state.dirty as u8,
        state.unmerged.is_some() as u8,
    ]);
    field(&mut h, state.head.as_deref().unwrap_or_default().as_bytes());
    for id in state.unmerged.iter().flatten() {
        field(
            &mut h,
            ledger
                .paths()
                .require(*id)
                .map_err(|e| invalid(e.to_string()))?,
        );
    }
    Ok(hex(&h.finalize()))
}

pub(super) fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}
