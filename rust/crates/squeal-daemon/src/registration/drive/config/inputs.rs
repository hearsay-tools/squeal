//! Replace only unmatched-input hints, preserving their original dates while
//! they still apply. Stable writes the same texts without a topic.
use super::*;
use crate::writer::{self, Job, Priority};
use squeal_json::{Value, object};
use squeal_keys::volatile::{VtPattern, strip_vt_control};
use squeal_store::StoreKind;

#[derive(Default)]
pub(super) struct Notes(Option<Vec<String>>);

pub(super) fn hint(text: &str) -> bool {
    text.starts_with("squeal.config.json: inputs key \"")
        || text.starts_with("squeal.config.json: inputs glob \"")
}

impl Notes {
    pub fn tick(&mut self, owner: &Owner, engine: &WorktreeEngine) -> io::Result<()> {
        let Some(current) = engine.unmatched_inputs() else {
            return Ok(());
        };
        if self.0.as_deref() == Some(current) {
            return Ok(());
        }
        let key = notes::key(&owner.id);
        if self.0.is_none() && current.is_empty() {
            let raw = writer::snapshot(&owner.pool.scratch, StoreKind::Main, |tx| {
                notes::read(tx, &key)
            })?;
            if !notes::list(raw)
                .iter()
                .any(|v| v["text"].as_str().is_some_and(hint))
            {
                self.0 = Some(vec![]);
                return Ok(());
            }
        }
        let at = epoch()?;
        let revision = engine.control().revision;
        let texts: Vec<_> = current
            .iter()
            .rev()
            .take(20)
            .rev()
            .map(|s| strip_vt_control(&s.into(), VtPattern::Node24_21))
            .collect();
        let replace = Job::new(owner.id.clone(), Priority::Ledger, move |tx| {
            let mut rows = notes::list(notes::read(tx, &key)?);
            let before = rows.len();
            let mut seen = HashSet::new();
            rows.retain(|v| match v["text"].as_str() {
                Some(s) if hint(s) => texts.iter().any(|t| t == s) && seen.insert(s.to_owned()),
                _ => true,
            });
            let changed = rows.len() != before;
            for text in &texts {
                if seen.insert(text.to_string()) {
                    rows.push(object! {"at"=>at, "revision"=>revision, "text"=>text});
                }
            }
            if !changed && rows.len() == before {
                return Ok(());
            }
            rows.drain(..rows.len().saturating_sub(20));
            let raw = if rows.is_empty() {
                String::new()
            } else {
                squeal_json::to_string(&Value::Array(rows))
            };
            notes::set(tx, &key, &raw)
        })
        .declared(|| writer::Effect::NoObservations);
        Request::new(replace).wait(&owner.pool.writer)?;
        self.0 = Some(current.to_vec());
        Ok(())
    }
}
