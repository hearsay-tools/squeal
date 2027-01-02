//! Snapshot the running groups once. Busy worktrees can enqueue more work
//! throughout a switch. Waiting for an empty queue would never finish.
use super::{
    Active, Connection, Duration, Host, Instant, Kind, OpenFlags, Result, kept, safe_database,
};

fn running(db: &Connection, daemon: &Active) -> Result<Vec<String>> {
    let mut query = db.prepare(
        "SELECT r.id FROM runs r JOIN worktrees w ON w.id=r.worktree_id
         WHERE r.ended_at IS NULL AND r.started_at >= w.daemon_started_at AND w.root=?",
    )?;
    let mut ids = vec![];
    for root in daemon.worktrees() {
        let root = root.to_str().ok_or("invalid worktree path")?;
        for id in query.query_map([root], |r| r.get(0))? {
            ids.push(id?);
        }
    }
    Ok(ids)
}

impl Host {
    pub(super) fn finish_groups(&self, list: &[Active]) -> Result<()> {
        let end = Instant::now() + Duration::from_secs(120);
        let mut groups = vec![];
        for p in kept(list).filter(|p| p.kind != Kind::Store) {
            let dir = p.common.join("squeal");
            if !dir.join("store.sqlite").try_exists()? {
                continue;
            }
            let path = safe_database(&dir, "store.sqlite")?;
            let db = Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
            )?;
            db.busy_timeout(Duration::from_secs(1))?;
            groups.push((p, running(&db, p)?, db));
        }
        for (p, ids, db) in groups {
            let mut active = db.prepare("SELECT 1 FROM runs WHERE id=? AND ended_at IS NULL")?;
            for id in ids {
                while active.exists([&id])? && self.alive(p)? {
                    if Instant::now() >= end {
                        return Err(
                            format!("test group {id} still running; retry after it ends").into(),
                        );
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
        Ok(())
    }
}
