//! The live activity rows stable's status and ps read. No periodic writes:
//! status probes the published directory itself, without trusting a pid.
use super::host_wait::write;
use super::*;
use crate::writer::Job;
use squeal_json::{Object, to_string};

const TOPIC: &str = "capacity:group-slot";

#[derive(Default, PartialEq, Clone)]
struct Rows {
    slow: String,
    groups: String,
    problem: Option<String>,
}

#[derive(Default)]
pub(super) struct Slots {
    wanted: Rows,
    shown: Option<Rows>,
}

impl Slots {
    pub fn observe(&mut self, e: &WorktreeEngine) {
        let mut rows = Rows::default();
        let mut groups = Object::new();
        for (name, activity, problem) in e.slot_waits() {
            if let Some(text) = problem {
                rows.problem.get_or_insert_with(|| text.to_owned());
            }
            if name == "slow" {
                rows.slow = to_string(activity);
            } else {
                groups.insert(name, activity.clone());
            }
        }
        if !groups.is_empty() {
            rows.groups = to_string(&squeal_json::Value::Object(groups));
        }
        self.wanted = rows;
    }

    pub fn still(&self) -> bool {
        self.shown.as_ref() == Some(&self.wanted)
    }

    pub fn retry(&mut self) {
        self.shown = None;
    }

    pub fn due(&mut self, id: &str) -> Option<Job<()>> {
        if self.still() {
            return None;
        }
        let rows = self.wanted.clone();
        self.shown = Some(rows.clone());
        let own = id.to_owned();
        Some(
            write(id, move |tx| {
                notes::set(tx, &format!("slow-tier:{own}"), &rows.slow)?;
                notes::set(tx, &format!("group-tier:{own}"), &rows.groups)?;
                match &rows.problem {
                    None => notes::clear(tx, &own, TOPIC),
                    Some(text) => {
                        if notes::latest(tx, &own, TOPIC)?.as_ref() == Some(text) {
                            return Ok(());
                        }
                        let mut note = Object::new();
                        note.insert("topic", TOPIC);
                        note.insert(
                            "at",
                            epoch().map_err(|e| {
                                rusqlite::Error::ToSqlConversionFailure(Box::new(e))
                            })?,
                        );
                        note.insert(
                            "text",
                            squeal_keys::volatile::strip_vt_control(
                                &text.as_str().into(),
                                squeal_keys::volatile::VtPattern::Node24_21,
                            ),
                        );
                        notes::insert(tx, &own, note, None)
                    }
                }
            })
            .declared(|| crate::writer::Effect::NoObservations),
        )
    }

    pub fn stop(&mut self, id: &str) -> Option<Job<()>> {
        self.wanted = Rows::default();
        self.due(id)
    }
}
