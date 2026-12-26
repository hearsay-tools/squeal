//! 032-777. How long each test file ran last in any worktree of the clone, at
//! any key (TS `newestForTestFile` with `durationOf`). It orders the
//! background of a worktree that has not run the file, and is no result.
use super::*;
use rusqlite::OptionalExtension;

/// The file-level check holds the whole file. One that an old daemon stored
/// holds only the time outside the tests, so their sum is the least.
pub(crate) fn newest(
    tx: &Transaction<'_>,
    files: &[TestFileRef],
) -> Result<HashMap<TestFileRef, u64>> {
    let mut newest = tx.prepare(
        "SELECT r.key,r.duration_ms FROM checks c JOIN results r ON r.check_id=c.id
        WHERE c.project=? AND c.test_path=? AND c.kind='file'
        ORDER BY r.recorded_at DESC,r.rowid DESC LIMIT 1",
    )?;
    let mut tests = tx.prepare(
        "SELECT total(r.duration_ms) FROM checks c JOIN results r ON r.check_id=c.id AND r.key=?
        WHERE c.project=? AND c.test_path=? AND c.kind='test'",
    )?;
    let mut times = HashMap::new();
    for f in files {
        let row = newest.query_row([&f.project, &f.path], |r| Ok((r.get(0)?, r.get(1)?)));
        let Some((key, file)): Option<(String, f64)> = row.optional()? else {
            continue;
        };
        let tests: f64 = tests.query_row([&key, &f.project, &f.path], |r| r.get(0))?;
        times.insert(f.clone(), file.max(tests).ceil() as u64);
    }
    Ok(times)
}
