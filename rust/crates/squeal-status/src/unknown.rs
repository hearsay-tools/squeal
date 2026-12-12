//! `unknownTestFilesOf(store, worktreeId, states, keys, at, now)`: the worktree's states as the
//! sections crate reads them (`StatesView`, from row 032-13's `WorktreeStates`), whether the
//! baseline is lookup-only, and `claimantOf`.

use squeal_json::{JsString, Object};
use squeal_sections::inputs::{FileTally, NotableState, StatesView};
use squeal_sections::keys::TestFileKey;
use squeal_sections::unknown::{UnknownReads, unknown_test_files};
use squeal_states::claimant_of;
use squeal_states::model::{TestFileRef, Validity};
use squeal_states::states::read_worktree_states;
use squeal_store::{Snapshot, StoreError};

use crate::snapshot::Reads;

/// The `unknownTestFiles` field, or none.
pub fn unknown_files(
    s: &Snapshot<'_>,
    wt: &str,
    keys: &[TestFileKey],
    lookup_only: bool,
    reads: &Reads<'_>,
) -> Result<Object, StoreError> {
    // The states sections read the same states in this transaction and keep them; read again.
    let states = read_worktree_states(s, wt)?;
    let files = states
        .files
        .iter()
        .map(|(id, file)| {
            let tally = FileTally {
                count: file.all.count,
                pending: file.all.validity[Validity::Pending.index()],
                unknown: file.all.validity[Validity::Unknown.index()],
            };
            (id.clone(), tally)
        })
        .collect();
    let notable = states
        .notable
        .iter()
        .map(|state| NotableState {
            kind: state.check.kind.as_str().to_owned(),
            project: state.check.project.clone(),
            test_path: state.check.test_path.clone(),
            outcome: state.outcome.as_str().to_owned(),
            validity: state.validity.as_str().to_owned(),
            summary: state.summary.as_deref().map(JsString::from),
        })
        .collect();
    let view = StatesView { files, notable };
    #[allow(clippy::cast_possible_truncation)]
    let now = reads.now as i64;
    let mut claimant = |row: &TestFileKey| -> Result<Option<String>, StoreError> {
        let Some(key) = &row.key else {
            return Ok(None);
        };
        let file = TestFileRef {
            project: row.project.clone(),
            path: row.path.clone(),
        };
        claimant_of(s, wt, &file, key, now)
    };
    let unknown = UnknownReads {
        states: &view,
        keys,
        lookup_only,
        claimant: &mut claimant,
        collation: reads.collation,
    };
    unknown_test_files(s, wt, unknown)
}
