//! Cursor, retry budget and edit provenance use the existing code-store meta keys.
use super::{Cursor, Entry, Id, Language, Pass, Round};
use crate::store::Metadata;
use squeal_json::{Object, Value, object, parse, to_string};
use std::collections::BTreeMap;

pub(super) fn decode(text: &Option<String>) -> Value {
    text.as_deref()
        .and_then(|s| parse(s).ok())
        .unwrap_or(Value::Null)
}
pub(super) fn mode(old: &Value, new: &Value, on: bool) -> &'static str {
    if on
        || old["revision"]
            .as_i64()
            .is_none_or(|rev| rev > new["revision"].as_i64().unwrap())
    {
        return "first";
    }
    if old["threshold"] != new["threshold"] {
        return "threshold";
    }
    if ["include", "exclude", "maxFileBytes", "rules"]
        .iter()
        .any(|&k| old[k] != new[k])
    {
        return "include";
    }
    if old["counterVersion"] != new["counterVersion"] {
        return "counter";
    }
    "edit"
}
struct Failure {
    blob: String,
    attempts: i64,
    retry: Option<i64>,
    error: String,
    threshold: Option<i64>,
    edited: Option<i64>,
}
impl Failure {
    fn json(&self) -> Value {
        let mut o = Object::new();
        o.insert("blob", &self.blob);
        o.insert("attempts", self.attempts);
        o.insert("retryAt", self.retry);
        o.insert("error", &self.error);
        if let Some(t) = self.threshold {
            o.insert("threshold", t)
        } else {
            o.insert("quiet", true)
        }
        if let Some(rev) = self.edited {
            o.insert("editedAt", rev)
        }
        o.into()
    }
}
type Marks = BTreeMap<Id, i64>;
pub(super) struct Meta {
    failed: BTreeMap<Id, Failure>,
    big: Marks,
    pulled: Marks,
}
fn marks(p: &mut Pass, raw: &Option<String>) -> Marks {
    decode(raw)
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|pair| Some((p.paths.intern(pair[0].as_str()?), pair[1].as_i64()?)))
        .collect()
}
fn save(p: &Pass, writes: &mut Metadata, name: &str, marks: &Marks) {
    let pairs = marks
        .iter()
        .map(|(&id, &rev)| (p.paths.get(id), rev))
        .collect::<Vec<_>>();
    writes.set(
        format!("{name}:{}", p.w),
        (!pairs.is_empty()).then(|| to_string(&pairs.into())),
    )
}
impl Meta {
    pub fn read(p: &mut Pass, r: &Round, cursor: Cursor) -> Self {
        let mut failed = BTreeMap::new();
        if let Some(all) = decode(&cursor.failed).as_object() {
            for (key, f) in all.iter() {
                let (Some(path), Some(blob)) = (key.as_str(), f["blob"].as_str()) else {
                    continue;
                };
                let id = p.paths.intern(path);
                failed.insert(
                    id,
                    Failure {
                        blob: blob.into(),
                        attempts: if p.started {
                            f["attempts"].as_i64().unwrap_or(0)
                        } else {
                            0
                        },
                        retry: if p.started {
                            f["retryAt"].as_i64()
                        } else {
                            Some(r.at)
                        },
                        error: f["error"].as_str().unwrap_or_default().into(),
                        threshold: f["threshold"].as_i64(),
                        edited: f["editedAt"].as_i64(),
                    },
                );
            }
        }
        Self {
            failed,
            big: if r.mode == "first" {
                Marks::new()
            } else {
                marks(p, &cursor.big)
            },
            pulled: if r.mode == "edit" {
                marks(p, &cursor.pulled)
            } else {
                Marks::new()
            },
        }
    }
    pub fn next_retry(&self) -> Option<i64> {
        self.failed.values().filter_map(|f| f.retry).min()
    }
    pub fn candidates(&self, at: i64) -> impl Iterator<Item = Id> {
        self.failed
            .iter()
            .filter_map(move |(&id, f)| f.retry.is_none_or(|t| t <= at).then_some(id))
    }
    pub fn due(&self, p: &Pass, r: &Round) -> Vec<Id> {
        self.candidates(r.at)
            .filter(|&id| {
                let f = &self.failed[&id];
                let path = p.paths.get(id);
                f.retry.is_some()
                    || (r.db.files.get(path).is_some_and(|file| file.blob == f.blob)
                        && Language::of(path)
                            .is_some_and(|lang| r.db.count(&f.blob, lang).is_some()))
            })
            .collect()
    }
    pub fn may_count(&self, id: Id, blob: &str, at: i64) -> bool {
        self.failed
            .get(&id)
            .is_none_or(|f| f.blob != blob || f.retry.is_some_and(|t| t <= at))
    }
    pub fn fail(&mut self, p: &Pass, r: &Round, id: Id, blob: &str, error: &str) {
        let prior = self.failed.get(&id);
        let same = prior.filter(|f| f.blob == blob);
        let attempts = same.map_or(1, |f| f.attempts + 1);
        let retry = match attempts {
            1 => Some(r.at + 5000),
            2 => Some(r.at + 60000),
            _ => None,
        };
        let quiet = same.map_or(r.mode != "edit", |f| f.threshold.is_none());
        let threshold = (!quiet).then(|| {
            prior
                .and_then(|f| f.threshold)
                .unwrap_or(r.policy.threshold)
        });
        let edited = same.map_or_else(
            || {
                if r.mode == "first" {
                    None
                } else {
                    p.changed.get(&id).copied()
                }
            },
            |f| f.edited,
        );
        self.failed.insert(
            id,
            Failure {
                blob: blob.into(),
                attempts,
                retry,
                error: error.split('\n').next().unwrap_or_default().into(),
                threshold,
                edited,
            },
        );
    }
    pub fn big_files(&mut self, p: &Pass, r: &Round, entries: &[Entry], since: i64) {
        for e in entries {
            if let Some(f) = &e.file
                && f.too_big
            {
                if r.mode != "first"
                    && let Some(&rev) = p.changed.get(&e.id)
                    && rev > since
                    && r.db.files.get(&f.path).is_none_or(|old| old.blob != f.blob)
                {
                    self.big.insert(e.id, rev);
                }
            } else {
                self.big.remove(&e.id);
            }
        }
    }
    pub fn judged(&mut self, p: &Pass, r: &Round, e: &mut Entry) {
        if let Some(f) = self.failed.remove(&e.id) {
            e.edited_under = f.threshold;
            e.quiet |= f.threshold.is_none() && e.count.as_ref().is_some_and(|c| c.blob == f.blob);
        }
        if r.mode == "edit" && p.committed.contains(&e.id) {
            self.pulled.insert(e.id, r.revision);
        } else {
            self.pulled.remove(&e.id);
        }
    }
    pub fn finish(&self, p: &Pass, r: &Round, counted: usize) -> (Metadata, Option<String>) {
        let mut writes = Metadata::default();
        let w = &p.w;
        let failures: Object = self
            .failed
            .iter()
            .map(|(&id, f)| (p.paths.get(id), f.json()))
            .collect();
        writes.set(
            format!("uncountable:{w}"),
            (!failures.is_empty()).then(|| to_string(&failures.into())),
        );
        save(p, &mut writes, "tooBigEdits", &self.big);
        save(p, &mut writes, "pulled", &self.pulled);
        writes.set(format!("pass:{w}"), Some(to_string(&r.cursor())));
        if r.mode != "edit" {
            let record = to_string(
                &object! {"revision"=>r.revision,"at"=>r.at,"reason"=>r.mode,"threshold"=>r.policy.threshold},
            );
            if r.mode == "first" && counted == 0 && !p.switched_on {
                return (writes, Some(record));
            }
            writes.set(format!("recount:{w}"), Some(record));
        }
        (writes, None)
    }
}
