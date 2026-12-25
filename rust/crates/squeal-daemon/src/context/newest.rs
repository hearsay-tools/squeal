//! Which failures a start names (032-679). A session that comes back after a
//! long pause has no other word of what began meanwhile, so the last ones to
//! begin are the first. A start names about 25 and counts the rest.
use super::*;
use squeal_states::model::{CheckId, Kind, KnownState};
use std::collections::HashMap;

/// A failure begins at the revision whose result was the first to fail, not
/// where its text changed. Those of one revision stay in the order of files.
const SQL: &str = "SELECT c.kind,c.project,c.test_path,c.full_name
    FROM known_states s JOIN checks c ON c.id=s.check_id
    WHERE s.worktree_id=?1 AND s.outcome='fail'
    ORDER BY (SELECT t.revision FROM transitions t WHERE t.worktree_id=?1 AND t.check_id=s.check_id
        AND t.to_outcome='fail' AND t.from_outcome IS NOT 'fail' ORDER BY t.id DESC LIMIT 1) DESC,
        c.project,c.test_path,c.kind,c.full_name LIMIT ?2";

/// The place of each failure that the record of a start keeps.
pub(super) struct Newest(HashMap<CheckId, usize>);

impl Newest {
    pub fn read(tx: &Transaction<'_>, worktree: &str) -> Result<Self> {
        let most = seed::named(worktree) as i64;
        let mut q = tx.prepare(SQL)?;
        let rows = q.query_map((worktree, most), |r| {
            let kind = Kind::of(r.get_ref(0)?.as_str()?).ok_or(Error::InvalidQuery)?;
            Ok(CheckId {
                kind,
                project: r.get(1)?,
                test_path: r.get(2)?,
                full_name: (kind == Kind::Test).then(|| r.get(3)).transpose()?,
            })
        })?;
        let places = rows.enumerate().map(|(i, check)| Ok((check?, i)));
        places.collect::<Result<_>>().map(Self)
    }

    pub fn place(&self, state: &KnownState) -> Option<usize> {
        self.0.get(&state.check).copied()
    }

    /// The failures of the record in its order, then all others.
    pub fn first<'a>(&self, known: &'a [KnownState]) -> Vec<&'a KnownState> {
        let mut all: Vec<_> = known.iter().collect();
        all.sort_by_key(|s| self.place(s).unwrap_or(usize::MAX));
        all
    }
}
