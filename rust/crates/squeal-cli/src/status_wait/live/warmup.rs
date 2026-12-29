//! Only this worktree's own forced checkpoint counts, even when every key
//! had a result before the first run started.
use super::*;

impl Live {
    pub(crate) fn wake_warmup(&self, end: Instant) -> io::Result<()> {
        self.explicit(Explicit::Wake(None), end)
    }

    pub(crate) fn warmup(&self, revision: i64, end: Instant) -> io::Result<String> {
        let receipt = self.call(end, |root, registration| Request::Explicit {
            root,
            registration,
            action: Explicit::Warmup(revision),
        })?;
        receipt["id"]
            .as_str()
            .filter(|id| !id.is_empty() && receipt["revision"] == revision)
            .map(str::to_owned)
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    }

    /// Neither an old green lookup nor another run's completion can finish this warm-up.
    pub(crate) fn warmup_end(&self, id: &str) -> io::Result<Option<(i64, bool)>> {
        let (row, owner) = squeal_store::read(&self.database()?, StoreKind::Main, |db| {
            squeal_states::reads::checkpoint_by_id(db, id)
        })
        .map_err(io::Error::other)?
        .ok_or(io::ErrorKind::NotFound)?;
        if owner != worktree_id_for(&self.root)? || row.lane.is_some() {
            return Err(io::Error::other("warm-up checkpoint provenance changed"));
        }
        Ok(row.end.map(|state| {
            (
                row.revision,
                state == "completed" && row.completed_at.is_some(),
            )
        }))
    }

    /// Progress, not the verdict. Follow runs_by_checkpoint and probe one
    /// file check per run member. A later edit invalidates earlier progress.
    pub(crate) fn warmup_done(&self, id: &str) -> io::Result<i64> {
        const DONE: &str = "SELECT count(*) FROM runs r
            CROSS JOIN json_each(r.test_files) f
            CROSS JOIN test_file_keys k
            CROSS JOIN checks c
            CROSS JOIN results v
            WHERE r.checkpoint_id=? AND k.worktree_id=r.worktree_id
              AND k.project=f.value->>'project' AND k.path=f.value->>'path'
              AND c.project=k.project AND c.test_path=k.path AND c.kind='file'
              AND v.check_id=c.id AND v.key=k.key AND v.run_id=r.id AND v.outcome!='unknown'";
        squeal_store::read(&self.database()?, StoreKind::Main, |db| {
            db.connection()
                .query_row(DONE, [id], |r| r.get(0))
                .map_err(|e| db.error(e))
        })
        .map_err(io::Error::other)
    }
}
