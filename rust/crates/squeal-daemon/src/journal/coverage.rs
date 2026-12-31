//! Main results have committed. Write the optional sidecar through this
//! clone's code writer, without replaying the main job or blocking the owner.
use super::*;
use rusqlite::params;
use squeal_remote::coverage::{COVERAGE_RECORD_VERSION, SharedRecord};

pub(crate) type Records = Vec<(String, Arc<SharedRecord>)>;
/// The records of each run, with its time.
pub(crate) type Timed = Vec<(i64, Records)>;

pub(super) struct Saving {
    pub token: u64,
    pub writer: Writer,
    pub request: Request<()>,
    pub commit: batch::Commit,
}
impl Journal {
    pub(super) fn coverage_job(&self) -> Option<Job<()>> {
        let run = self.engine.pending_run()?;
        let records = self.engine.pending_coverage();
        if records.is_empty() {
            return None;
        }
        Some(self.record_job(vec![(run.batch.at, records)]))
    }
    pub(crate) fn coverage_stats(&self) -> CoverageStats {
        self.mapper.stats
    }
    pub(super) fn poll_local(&mut self) {
        let request = if let Some(request) = self.local_save.take() {
            request
        } else if let Some(records) = self.mapper.poll(&self.bundle) {
            Request::new(self.record_job(records))
        } else {
            return;
        };
        match self
            .writer
            .code()
            .ok_or_else(|| io::Error::other("missing code writer"))
            .and_then(|w| request.poll(&w))
        {
            Ok(Step::Pending(request)) => self.local_save = Some(request),
            Ok(Step::Committed(())) => self.notify_coverage_committed(),
            Err(e) => self.coverage_error(e),
        }
    }
    fn coverage_error(&mut self, e: io::Error) {
        self.mapper.stats.drops += 1;
        eprintln!("coverage for {}: {e}", self.engine.worktree());
    }
    fn record_job(&self, runs: Timed) -> Job<()> {
        let all = runs.iter().flat_map(|(_, r)| r);
        let saved = self.saved_records.save(all.map(|(key, _)| key.as_str()));
        Job::new(
            self.engine.worktree().to_owned(),
            Priority::Ledger,
            move |tx| {
                let mut parts = tx.prepare(
                    "INSERT INTO coverage_parts(hash,part,used_at) VALUES(?,?,?)
                     ON CONFLICT(hash) DO UPDATE SET used_at=max(used_at,excluded.used_at) RETURNING id",
                )?;
                let mut save = tx.prepare(
                    "INSERT INTO coverage(result_key,provider_version,record,recorded_at) VALUES(?,?,?,?)
                     ON CONFLICT DO UPDATE SET record=excluded.record,
                         recorded_at=max(excluded.recorded_at, recorded_at+1)",
                )?;
                let records = runs.iter().flat_map(|(at, r)| r.iter().map(move |r| (at, r)));
                for (at, (key, record)) in records {
                    let manifest = manifest(record, |hash, part| {
                        parts.query_row(params![hash,part,at],|r|r.get(0))
                    })?;
                    save.execute(params![key,COVERAGE_RECORD_VERSION,manifest,at])?;
                }
                Ok(())
            },
        ).signal_commit(saved)
    }
    pub(super) fn save_coverage(&mut self, saving: Saving) -> io::Result<Progress> {
        match saving.request.poll(&saving.writer) {
            Ok(Step::Pending(request)) => {
                self.code = Some(Saving { request, ..saving });
                return Ok(Progress::Pending);
            }
            Ok(Step::Committed(())) => self.notify_coverage_committed(),
            Err(e) => self.coverage_error(e),
        }
        self.committed(saving.token, saving.commit)
    }
}
// 015 D4. Byte-aligned nonterminal DEFLATE blocks compose with the
// precompressed terminal tail. The first block is the manifest marker.
fn stored(out: &mut Vec<u8>, bytes: &[u8]) {
    for chunk in bytes.chunks(u16::MAX as usize) {
        let len = chunk.len() as u16;
        out.push(0);
        out.extend(len.to_le_bytes());
        out.extend((!len).to_le_bytes());
        out.extend(chunk);
    }
}
fn manifest(
    record: &SharedRecord,
    mut put: impl FnMut(&str, &[u8]) -> rusqlite::Result<i64>,
) -> rusqlite::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    stored(&mut bytes, br#"{"v":1,"sources":[],"parts":"#);
    let mut pairs = Vec::new();
    let (mut at, mut id) = (0, 0);
    for part in &record.parts {
        let next = put(&part.hash, &part.bytes)?;
        pairs.extend([part.at as i64 - at, next - id]);
        at = part.at as i64;
        id = next;
    }
    let array = |values: Vec<i64>| squeal_json::to_string(&squeal_json::Value::from(values));
    stored(
        &mut bytes,
        format!(
            "{},\"unreadAt\":{},",
            array(pairs),
            array(record.unread.iter().map(|n| *n as i64).collect())
        )
        .as_bytes(),
    );
    bytes.extend(&record.tail);
    Ok(bytes)
}
