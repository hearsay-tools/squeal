//! 032-1126. Runner notes are status evidence, not a reason to block a
//! running tier on the writer. Bound even the batch waiting behind a write.
use super::*;
use crate::{
    journal::queue::{Request, Step},
    writer::{Job, Priority},
};
use squeal_json::{JsString, Value, to_string};

#[derive(Default)]
pub(super) struct Pending {
    writing: Option<Request<()>>,
    batch: Vec<Value>,
}

impl Pending {
    pub fn still(&self) -> bool {
        self.writing.is_none() && self.batch.is_empty()
    }

    pub fn push(&mut self, at: i64, revision: i64, text: JsString, topic: Option<JsString>) {
        let mut note = notes::plain(at, text, topic);
        note.insert("revision", revision);
        notes::append(&mut self.batch, Value::Object(note));
    }

    fn next(&mut self, owner: &Owner) -> Option<Request<()>> {
        if self.writing.is_some() || self.batch.is_empty() {
            return self.writing.take();
        }
        let batch = std::mem::take(&mut self.batch);
        let key = notes::key(&owner.id);
        let job = Job::new(owner.id.clone(), Priority::Ledger, move |tx| {
            let mut rows = notes::list(notes::read(tx, &key)?);
            for note in &batch {
                // A new host can announce the same problem on every start.
                // Keep a changed answer (including recovery) on its own topic.
                if let Some(topic) = note.get("topic")
                    && let Some(last) = rows.iter().rfind(|r| r.get("topic") == Some(topic))
                    && last["text"] == note["text"]
                {
                    continue;
                }
                notes::append(&mut rows, note.clone());
            }
            notes::set(tx, &key, &to_string(&Value::Array(rows)))
        });
        Some(Request::new(
            job.declared(|| crate::writer::Effect::NoObservations),
        ))
    }

    pub fn tick(&mut self, owner: &Owner) {
        if let Some(job) = self.next(owner) {
            match job.poll(&owner.pool.writer) {
                Ok(Step::Pending(request)) => self.writing = Some(request),
                Ok(Step::Committed(())) => (),
                Err(e) => eprintln!("runner notes for {}: {e}", owner.id),
            }
        }
    }

    pub fn stop(mut self, owner: &Owner) {
        while let Some(job) = self.next(owner) {
            if let Err(e) = job.wait(&owner.pool.writer) {
                eprintln!("runner notes for {}: {e}", owner.id);
            }
        }
    }
}

#[test]
fn a_burst_is_bounded_even_while_the_writer_is_busy() {
    let mut pending = Pending::default();
    for i in 0..40 {
        pending.push(i, 2, format!("plain {i}").into(), None);
    }
    let topic = "jest-project:unit";
    for i in 0..4 {
        pending.push(i, 3, format!("unavailable {i}").into(), Some(topic.into()));
    }
    pending.push(
        50,
        4,
        "\x1b[32mreads again\x1b[0m".into(),
        Some(topic.into()),
    );
    let rows = pending.batch;
    assert_eq!(rows.len(), 20);
    assert_eq!(rows[16]["text"], "plain 39");
    assert_eq!(rows[17]["text"], "unavailable 2");
    assert_eq!(rows[19]["text"], "reads again");
    assert_eq!(rows[19]["revision"].as_i64(), Some(4));
}
