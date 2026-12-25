use super::*;
use squeal_store::{ReadOptions, StoreKind, read_with};
use std::collections::HashSet;

impl Live {
    pub(in crate::run) fn begin(
        &self,
        plan: &Plan,
        first: &Value,
        selection: &selection::Selection,
    ) -> io::Result<selection::Receipt> {
        let withdrawals = first["withdrawals"]
            .as_i64()
            .ok_or(io::ErrorKind::InvalidData)?;
        let receipt = self.send(|root, registration| Request::Explicit {
            root,
            registration,
            action: Explicit::Checkpoint {
                revision: selection.revision,
                withdrawals,
                fast: plan.args.mode == Mode::Fast,
                force: plan.args.force,
            },
        })?;
        if receipt["revision"] != selection.revision
            || receipt["total"] != selection.files.len() as i64
        {
            return Err(io::Error::other(
                "the inventory changed during the checkpoint",
            ));
        }
        let id = receipt["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .map(String::from)
            .ok_or(io::ErrorKind::InvalidData)?;
        let unknown: HashSet<_> = receipt["unknown"]
            .as_array()
            .ok_or(io::ErrorKind::InvalidData)?
            .iter()
            .filter_map(TestFileRef::from_json)
            .collect();
        let queued = receipt["queued"]
            .as_i64()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n + unknown.len() <= selection.files.len())
            .ok_or(io::ErrorKind::InvalidData)?;
        Ok(selection::Receipt {
            id,
            queued,
            unknown,
        })
    }

    fn resting(&self) -> io::Result<bool> {
        let reply = whole(|| self.inventory(false), || self.pause())?;
        let mut rows = reply["files"].as_array().into_iter().flatten();
        Ok(rows.any(|row| row["rests"].as_bool() == Some(true)))
    }

    /// Why a file has no result, as its last run left it in the store.
    pub(in crate::run) fn reason(&self, file: &TestFileRef) -> Option<String> {
        let db = self.layout.database(StoreKind::Main).ok()?;
        let worktree = worktree_id_for(&self.root).ok()?;
        squeal_store::read(&db, StoreKind::Main, |s| {
            s.connection()
                .query_row(
                    "SELECT s.summary FROM known_states s JOIN checks c ON c.id=s.check_id
                     WHERE s.worktree_id=? AND c.project=? AND c.test_path=?
                     AND (s.outcome='unknown' OR s.validity='unknown') AND s.summary<>''
                     ORDER BY c.id LIMIT 1",
                    (&worktree, &file.project, &file.path),
                    |row| row.get(0),
                )
                .map_err(|e| s.error(e))
        })
        .ok()
    }

    /// Completion is a committed writer fact, not a local count of current files.
    /// Its row keeps the request's revision until it completes, then names the
    /// one it was confirmed at. A final live refresh still has to corroborate the selected file keys.
    pub(in crate::run) fn wait_checkpoint(
        &self,
        id: &str,
        revision: i64,
        fast: bool,
        rests: bool,
    ) -> io::Result<()> {
        let db = self.layout.database(StoreKind::Main)?;
        let worktree = worktree_id_for(&self.root)?;
        loop {
            let obs = self.snapshot(false, false)?;
            if obs["observation"]["held"].as_bool() == Some(true) {
                return Err(io::Error::other("validation is on hold"));
            }
            let remaining = self.end.saturating_duration_since(Instant::now());
            let options = ReadOptions {
                retry: remaining.min(squeal_store::READ_RETRY),
                busy_timeout: remaining.min(squeal_store::BUSY_TIMEOUT),
            };
            let (row, owner) = read_with(&db, StoreKind::Main, options, |s| {
                squeal_states::reads::checkpoint_by_id(s, id)
            })
            .map_err(io::Error::other)?
            .ok_or(io::ErrorKind::NotFound)?;
            if owner != worktree
                || row.revision < revision
                || row.lane.as_deref() != fast.then_some("fast")
            {
                return Err(io::Error::other("checkpoint provenance changed"));
            }
            match row.end.as_deref() {
                Some("completed") if row.completed_at.is_some() => return Ok(()),
                // 003-52: the runners that listed are done. The verdict names the other.
                Some(_) if obs["observation"]["failedRunners"].as_i64().is_some() => return Ok(()),
                // 032-585: a file that rests got no run, and all others are done.
                Some(_) if rests || self.resting()? => return Ok(()),
                Some(end) => {
                    let mut why = format!("checkpoint ended {end}");
                    if let Ok(now) = self.revision()
                        && now != revision
                    {
                        why += &format!(
                            "; revision {now} was recorded after the request's revision {revision}"
                        );
                    }
                    return Err(io::Error::other(why));
                }
                None => self.pause().map_err(|_| {
                    io::Error::new(
                        io::ErrorKind::TimedOut,
                        "the deadline passed before checkpoint completion",
                    )
                })?,
            }
        }
    }
}
