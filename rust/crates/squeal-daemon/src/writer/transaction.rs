use super::{Completion, Job, database::Database, queue::Queue};
use rusqlite::{Connection, ErrorCode, Transaction, TransactionBehavior};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};
use std::{io, thread};

pub(super) struct Worker<'a> {
    pub store: Database,
    pub db: Option<Connection>,
    pub queue: &'a Queue,
}

impl Worker<'_> {
    pub fn execute<T>(&mut self, job: Job<T>) -> Completion<T> {
        if self.db.is_none() {
            match self.store.writer(false) {
                Ok(db) => self.db = Some(db),
                Err(error) => {
                    let reply = Completion::RolledBack { job, error };
                    self.queue.finished(&reply);
                    return reply;
                }
            }
        }
        let reply = self.run(job);
        // Only a conditional job returning None and a successful ROLLBACK
        // can produce Interrupted here. SQLite errors are wrapped as Other.
        if matches!(&reply, Completion::RolledBack { error, .. } if error.kind() == io::ErrorKind::Interrupted)
        {
            self.queue.cancelled();
            return reply;
        }
        // Never leak failed transaction or connection state to a peer.
        if !matches!(reply, Completion::Committed(_)) {
            self.db.take();
        }
        self.queue.finished(&reply);
        reply
    }

    fn run<T>(&self, job: Job<T>) -> Completion<T> {
        let db = self.db.as_ref().unwrap();
        let before = db.total_changes();
        let tx = match begin(db, self.queue, job.behavior) {
            Ok(tx) => tx,
            Err(error) => return Completion::RolledBack { job, error },
        };
        let start = Instant::now();
        let result = self.store.validate(&tx).and_then(|_| {
            catch_unwind(AssertUnwindSafe(|| (job.apply)(&tx)))
                .map_err(|_| io::Error::other("writer job panicked"))?
                .map_err(io::Error::other)
        });
        // Keep the handle on COMMIT failure. A successful explicit ROLLBACK
        // is proof. Autocommit alone cannot distinguish commit from abort.
        let error = match result {
            Err(error) => error,
            Ok(None) => io::ErrorKind::Interrupted.into(),
            Ok(Some(value)) => match tx.execute_batch("COMMIT") {
                Ok(()) => {
                    let committed = Instant::now();
                    if let Some(stamp) = &job.result {
                        let _ = stamp.set(committed);
                    }
                    self.queue
                        .record(&job, committed - start, db.total_changes() - before, false);
                    return Completion::Committed(value);
                }
                Err(error) => io::Error::other(error),
            },
        };
        let rollback = tx.rollback();
        self.queue.record(&job, start.elapsed(), 0, true);
        match rollback {
            Ok(()) => Completion::RolledBack { job, error },
            Err(rollback) => {
                Completion::Ambiguous(io::Error::other(format!("{error}; rollback: {rollback}")))
            }
        }
    }

    pub fn shrink(&mut self) -> rusqlite::Result<Option<bool>> {
        let Some(db) = &self.db else { return Ok(None) };
        let checkpoint = db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0));
        db.execute_batch("PRAGMA shrink_memory")?;
        checkpoint.map(Some)
    }

    pub fn close(self) -> io::Result<()> {
        if let Some(db) = self.db {
            db.close().map_err(|(_, e)| io::Error::other(e))?;
        }
        Ok(())
    }
}

// No SQLite busy handler inside a transaction. Measure actual lock contention
// separately from queue delay and the time spent executing the batch.
fn begin<'a>(
    db: &'a Connection,
    queue: &Queue,
    behavior: TransactionBehavior,
) -> io::Result<Transaction<'a>> {
    for delay in [1, 2, 4, 8, 16, 32, 0] {
        let started = Instant::now();
        match Transaction::new_unchecked(db, behavior) {
            Ok(tx) => return Ok(tx),
            Err(e) if e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) => {
                if delay > 0 {
                    thread::sleep(Duration::from_millis(delay));
                }
                queue.busy(started.elapsed());
                if delay == 0 {
                    return Err(io::Error::new(io::ErrorKind::WouldBlock, e));
                }
            }
            Err(e) => return Err(io::Error::other(e)),
        }
    }
    unreachable!()
}
