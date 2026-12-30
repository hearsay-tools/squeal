//! 032-613: the note about links to a folder that nobody reads.
use super::queue::{Request, Step};
use crate::{
    registration::notes,
    writer::{Job, Priority, Writer},
};
use rusqlite::Transaction;
use squeal_engine::assembly::WorktreeEngine;
use std::io;

const TOPIC: &str = "packages:linked";

/// What the note says, and the write that is under way.
#[derive(Default)]
pub(super) struct Linked {
    said: String,
    pub job: Option<Request<()>>,
}

pub(super) fn load(tx: &Transaction<'_>, id: &str) -> rusqlite::Result<Linked> {
    let said = notes::latest(tx, id, TOPIC)?.unwrap_or_default();
    Ok(Linked { said, job: None })
}

impl Linked {
    /// At most one write is under way. An error only loses what it says.
    pub fn poll(&mut self, e: &WorktreeEngine, writer: &Writer) {
        if let Some(job) = self.job.take() {
            match job.poll(writer) {
                Ok(Step::Pending(job)) => return self.job = Some(job),
                Ok(Step::Committed(())) => (),
                Err(e) => eprintln!("linked folders: {e}"),
            }
        }
        if let Some(note) = e.unread_links().filter(|note| *note != self.said) {
            match save(e.worktree(), &note) {
                Ok(job) => self.job = Some(Request::new(job)),
                Err(e) => eprintln!("linked folders: {e}"),
            }
            self.said = note;
        }
    }
}

fn save(id: &str, note: &str) -> io::Result<Job<()>> {
    if !note.is_empty() {
        return notes::add(id, note, Some(TOPIC), None, None);
    }
    let own = id.to_owned();
    let clear = move |tx: &Transaction<'_>| notes::clear(tx, &own, TOPIC);
    Ok(Job::new(id.to_owned(), Priority::Ledger, clear).declared(notes::note_only))
}

#[cfg(test)]
pub(super) fn review_save(id:&str,note:&str)->Job<()> { save(id,note).unwrap() }
