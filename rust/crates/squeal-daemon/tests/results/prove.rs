use rusqlite::{params, types::ValueRef};
use sha2::{Digest, Sha256};
use squeal_json::{Value, array, object};

/// The witness a Rust run leaves, for rows which a test wrote with SQL.
/// Without it a stored pass is not a verified result (032-545).
pub fn prove(tx: &rusqlite::Transaction<'_>, wt: &str) -> rusqlite::Result<()> {
    prove_by(tx, wt, wt)
}

/// The same for rows inherited from a run of `producer`.
pub fn prove_by(tx: &rusqlite::Transaction<'_>, wt: &str, producer: &str) -> rusqlite::Result<()> {
    fn feed(hash: &mut Sha256, row: &rusqlite::Row<'_>) -> rusqlite::Result<()> {
        for i in 0..row.as_ref().column_count() {
            match row.get_ref(i)? {
                ValueRef::Null => hash.update(b"N"),
                ValueRef::Integer(n) => {
                    hash.update(b"I");
                    hash.update(n.to_le_bytes());
                }
                ValueRef::Real(n) => {
                    hash.update(b"R");
                    hash.update(n.to_le_bytes());
                }
                ValueRef::Text(s) => {
                    hash.update(b"T");
                    hash.update((s.len() as u64).to_le_bytes());
                    hash.update(s);
                }
                ValueRef::Blob(_) => panic!("no blobs"),
            }
        }
        Ok(())
    }
    tx.execute(
        "INSERT OR REPLACE INTO runs(id,worktree_id,revision,test_files,log_dir,started_at,ended_at,end_state)
         VALUES('proof',?,1,'[]','/tmp/log',1,2,'completed')",
        [producer],
    )?;
    let mut run = Sha256::new();
    tx.query_row(
        "SELECT id,worktree_id,revision,test_files,checkpoint_id,log_dir,started_at,ended_at,end_state
         FROM runs WHERE id='proof'",
        [],
        |r| feed(&mut run, r),
    )?;
    let run = run.finalize();
    let mut files =
        tx.prepare("SELECT project,path,key FROM test_file_keys WHERE worktree_id=?")?;
    let files = files
        .query_map([wt], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<(String, String, Option<String>)>>>()?;
    for (project, path, file_key) in files {
        let mut rows = tx.prepare(
            "SELECT s.check_id,c.kind,c.full_name,s.outcome,s.duration_ms,s.location_path,
             s.location_line,s.location_column,s.summary,s.fingerprint,s.observed_at,s.commit_sha,
             s.origin_kind,s.origin_worktree,s.origin_commit
             FROM checks c JOIN known_states s ON s.check_id=c.id WHERE s.worktree_id=?
             AND c.project=? AND c.test_path=? ORDER BY c.kind,c.full_name",
        )?;
        let args = params![wt, project, path];
        let order = rows
            .query_map(args, |r| r.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let key = format!(
            "dev.results.{}",
            squeal_json::to_string(&array![wt, &project, &path])
        );
        let body = squeal_json::to_string(&object! {
            "run" => "proof", "revision" => 1, "commit" => Value::Null, "dirty" => false,
            "at" => 1, "key" => file_key.as_ref(), "remote" => Value::Null,
            "order" => order.into_iter().map(Value::from).collect::<Vec<_>>(),
            "producer" => producer,
        });
        let mut hash = Sha256::new();
        hash.update(run);
        hash.update(&key);
        hash.update(&body);
        let mut rows = rows.query(args)?;
        while let Some(row) = rows.next()? {
            feed(&mut hash, row)?;
        }
        let sum = squeal_keys::digest::hex(&hash.finalize());
        tx.execute(
            "INSERT OR REPLACE INTO meta VALUES(?,?)",
            params![key, format!("{sum}:{body}")],
        )?;
    }
    Ok(())
}
