//! Inputs from the main-store/closure index, resolved against this store's own
//! coverage timestamps. Absence of a source differs from unread or stale bytes.
use super::Step;
use crate::store::{CodeFile, CoverageRecord, CoverageSource};
use squeal_json::{Object, Value, number};
use squeal_keys::{
    digest::{sha1_16, sha1_hex},
    js::{sort_utf16, sorted_unique},
};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Pending {
    Imports,
    Run,
    Record,
}
impl Pending {
    fn name(self) -> &'static str {
        match self {
            Self::Imports => "imports",
            Self::Run => "run",
            Self::Record => "record",
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Unknown {
    Unkeyed,
    Skipped,
    NoRecord,
    Unread,
    NoLoader,
}
impl Unknown {
    fn name(self) -> &'static str {
        match self {
            Self::Unkeyed => "unkeyed",
            Self::Skipped => "skipped",
            Self::NoRecord => "no-record",
            Self::Unread => "unread",
            Self::NoLoader => "no-loader",
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Condition<'a> {
    /// A current result key, with no skipped tests. Recheck its record each step.
    Ready(&'a str),
    Pending(Pending),
    Unknown(Unknown),
}
#[derive(Clone, Copy, Debug)]
pub struct Loader<'a> {
    pub project: &'a str,
    pub test_path: &'a str,
    pub condition: Condition<'a>,
    pub runner: Option<&'a str>,
}
impl<'a> Loader<'a> {
    pub fn ready(test_path: &'a str, key: &'a str) -> Self {
        Self {
            project: "",
            test_path,
            condition: Condition::Ready(key),
            runner: None,
        }
    }
}
pub(super) struct Signature<'a> {
    pub ready: Vec<(&'a str, &'a str)>,
    pub unchanged: bool,
    pub reuse_early: bool,
    pending: Option<Pending>,
    unknown: Option<Unknown>,
    waiting: i64,
    set: String,
    runners: Vec<String>,
    signature: String,
}
/// A loader with the right blob contributes a source. Others may still block judgement.
pub(super) struct Evidence<'a> {
    pub sources: Vec<&'a CoverageSource>,
    pub paths: Vec<&'a str>,
    pub ready: usize,
    pub pending: Option<Pending>,
    pub unknown: Option<Unknown>,
    pub drop: bool,
    pub summary: Object,
    pub unchanged: bool,
    pub signature: String,
    pub reuse_early: bool,
}
/// One record by path. Each source file asks each record of a test that loads
/// it, so a search through the sources takes files times loaders times sources.
pub(super) struct Indexed<'a> {
    sources: HashMap<&'a str, &'a CoverageSource>,
    unread: HashSet<&'a str>,
}
impl<'a> Indexed<'a> {
    pub fn new(record: &'a CoverageRecord) -> Self {
        let mut sources = HashMap::with_capacity(record.sources.len());
        for source in &record.sources {
            // The first one of a path, as in a search from the start.
            sources.entry(source.path.as_str()).or_insert(source);
        }
        Self {
            sources,
            unread: record.unread.iter().map(String::as_str).collect(),
        }
    }
}
impl Evidence<'_> {
    pub fn early(&self) -> bool {
        self.pending.is_some() || self.unknown.is_some()
    }
}
impl<'a> Signature<'a> {
    pub fn new(
        records_by_key: &HashMap<&str, Option<(i64, Vec<u8>)>>,
        step: &Step<'a>,
        file: &CodeFile,
        before: &Value,
        start: bool,
        quiet: bool,
    ) -> Self {
        let loaders = step
            .loaders
            .get(file.path.as_str())
            .map(Vec::as_slice)
            .unwrap_or_default();
        let mut pending = (!step.listed).then_some(Pending::Run);
        let mut unknown = (step.listed && loaders.is_empty()).then_some(Unknown::NoLoader);
        let mut waiting = 0_i64;
        let mut tests = Vec::new();
        let mut ready = Vec::new();
        let mut records = Vec::new();
        let mut runners = Vec::new();
        if step.listed {
            for l in loaders {
                if !matches!(l.condition, Condition::Pending(Pending::Imports)) {
                    tests.push(format!("{}\0{}", l.project, l.test_path));
                }
                match l.condition {
                    Condition::Pending(reason) => {
                        waiting += 1;
                        pending = Some(pending.map_or(reason, |old| old.min(reason)));
                    }
                    Condition::Unknown(cause) => {
                        unknown = Some(unknown.map_or(cause, |old| old.min(cause)));
                        if let Some(r) = l.runner {
                            runners.push(r.to_string());
                        }
                    }
                    Condition::Ready(key) => {
                        if let Some((time, _)) = &records_by_key[key] {
                            records.push(format!("{key} {time}"));
                            ready.push((l.test_path, key));
                        } else {
                            waiting += 1;
                            pending.get_or_insert(Pending::Record);
                        }
                    }
                }
            }
        }
        sort_utf16(&mut tests);
        sort_utf16(&mut records);
        let set = if tests.is_empty() {
            "no-loader".into()
        } else {
            sha1_16(&tests.join("\n"))
        };
        let mut signature = vec![
            file.blob.clone(),
            format!("counter {}", file.counter_version),
            format!("crap {}", number(step.threshold)),
        ];
        signature.extend(records);
        let signature = sha1_hex(&[signature.join("\n").as_bytes()]);
        let unchanged = !start
            && !quiet
            && unknown.is_none()
            && pending.is_none()
            && before["state"] == "judged"
            && before["signature"] == signature.as_str();
        let reuse_early = !start
            && before["blob"] == file.blob.as_str()
            && before["early"] == signature.as_str()
            && !(unknown == Some(Unknown::Skipped) && before["loaders"] != set.as_str());
        Self {
            ready,
            unchanged,
            reuse_early,
            pending,
            unknown,
            waiting,
            set,
            runners,
            signature,
        }
    }
    pub fn needed(&self) -> &[(&'a str, &'a str)] {
        if self.unchanged
            || (self.reuse_early && (self.pending.is_some() || self.unknown.is_some()))
        {
            &[]
        } else {
            &self.ready
        }
    }
    pub fn evidence<'b>(
        self,
        records: &'b HashMap<&str, Indexed<'b>>,
        file: &CodeFile,
        before: &Value,
    ) -> Evidence<'b>
    where
        'a: 'b,
    {
        let mut sources = Vec::new();
        let mut paths = Vec::new();
        let mut unread = false;
        for &(path, key) in self.needed() {
            let Some(record) = records.get(key) else {
                unread = true;
                continue;
            };
            if record.unread.contains(file.path.as_str()) {
                unread = true;
                continue;
            }
            if let Some(&source) = record.sources.get(file.path.as_str()) {
                if source.blob != file.blob {
                    unread = true;
                    continue;
                }
                sources.push(source);
                paths.push(path);
            }
        }
        let Self {
            ready,
            unchanged,
            reuse_early,
            pending,
            mut unknown,
            waiting,
            set,
            runners,
            signature,
        } = self;
        if unread && pending.is_none() && unknown.is_none() {
            unknown = Some(Unknown::Unread);
        }
        let drop = unknown.is_some() && before["loaders"] != set.as_str();
        let mut summary = Object::new();
        if let Some(cause) = unknown {
            summary.insert("state", "unknown");
            summary.insert("blob", &file.blob);
            summary.insert("cause", cause.name());
            summary.insert("loaders", set);
            if cause == Unknown::NoRecord && !runners.is_empty() {
                summary.insert("runners", sorted_unique(runners));
            }
        } else if let Some(reason) = pending {
            summary.insert("state", "pending");
            summary.insert("blob", &file.blob);
            summary.insert("reason", reason.name());
            summary.insert("waiting", waiting);
            if let Some(set) = before["loaders"].as_str() {
                summary.insert("loaders", set);
            }
        } else {
            summary.insert("state", "judged");
            summary.insert("blob", &file.blob);
            summary.insert("signature", &signature);
            summary.insert("loaders", set);
        }
        Evidence {
            sources,
            paths,
            ready: ready.len(),
            pending,
            unknown,
            drop,
            summary,
            unchanged,
            signature,
            reuse_early,
        }
    }
}
