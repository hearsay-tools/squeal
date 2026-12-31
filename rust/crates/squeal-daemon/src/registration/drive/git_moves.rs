//! 032-1266. What the repository says is no file of a revision, so nothing told
//! why a result went stale with it. This keeps when each part last changed.
use super::*;
use crate::{
    journal::queue::{Request, Step},
    writer::{Job, Priority},
};
use squeal_engine::keying::KeyedGit;
use squeal_json::{Value, parse, to_string};

#[derive(Default)]
pub(super) struct Moves {
    keyed: Option<KeyedGit>,
    batch: Vec<(&'static str, i64)>,
    writing: Option<Request<()>>,
}

impl Moves {
    pub fn still(&self) -> bool {
        self.writing.is_none() && self.batch.is_empty()
    }

    pub fn tick(&mut self, owner: &Owner, now: Option<KeyedGit>) -> io::Result<()> {
        if let Some(now) = now
            && self.keyed.as_ref() != Some(&now)
        {
            let moved = self.keyed.iter().flat_map(|was| was.moved(&now));
            let at = epoch()?;
            self.batch.extend(moved.map(|name| (name, at)));
            self.keyed = Some(now);
        }
        if let Some(job) = self.next(owner) {
            match job.poll(&owner.pool.writer) {
                Ok(Step::Pending(job)) => self.writing = Some(job),
                Ok(Step::Committed(())) => (),
                Err(e) => eprintln!("git notes for {}: {e}", owner.id),
            }
        }
        Ok(())
    }

    pub fn stop(mut self, owner: &Owner) {
        while let Some(job) = self.next(owner) {
            if let Err(e) = job.wait(&owner.pool.writer) {
                eprintln!("git notes for {}: {e}", owner.id);
            }
        }
    }

    fn next(&mut self, owner: &Owner) -> Option<Request<()>> {
        if self.writing.is_none() && !self.batch.is_empty() {
            let batch = std::mem::take(&mut self.batch);
            let key = format!("{}{}", squeal_store::GIT_MOVES, owner.id);
            let job = Job::new(owner.id.clone(), Priority::Ledger, move |tx| {
                let known = notes::read(tx, &key)?.and_then(|raw| parse(&raw).ok());
                let mut all = known
                    .and_then(|v| v.as_object().cloned())
                    .unwrap_or_default();
                for (name, at) in &batch {
                    all.insert(*name, *at);
                }
                notes::set(tx, &key, &to_string(&Value::Object(all)))
            });
            self.writing = Some(Request::new(job.declared(notes::note_only)));
        }
        self.writing.take()
    }
}
