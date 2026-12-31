//! The tests that load source files, as the main store and the import lists
//! give them. A judgement asks this store itself for their records.
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Pending {
    Imports,
    Run,
    Record,
}
impl Pending {
    pub(super) fn name(self) -> &'static str {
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
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Unkeyed => "unkeyed",
            Self::Skipped => "skipped",
            Self::NoRecord => "no-record",
            Self::Unread => "unread",
            Self::NoLoader => "no-loader",
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Condition<'a> {
    /// A current result key, with no skipped tests. Recheck its record each step.
    Ready(&'a str),
    Pending(Pending),
    Unknown(Unknown),
}
/// The paths that a test loads, as slots of `Names`. Thousands of tests with
/// hundreds of paths each share these lists with the engine.
pub trait Walk: Send + Sync {
    fn slots(&self) -> Box<dyn Iterator<Item = usize> + '_>;
}
impl Walk for Vec<usize> {
    fn slots(&self) -> Box<dyn Iterator<Item = usize> + '_> {
        Box::new(self.iter().copied())
    }
}
/// One test file of one project. Each step names it once.
#[derive(Clone)]
pub struct Loader<'a> {
    pub project: &'a str,
    pub test_path: &'a str,
    pub condition: Condition<'a>,
    /// From this time on, a ready one without a record is `Unknown::NoRecord`:
    /// it will not come any more. One that comes later still counts.
    pub until: Option<i64>,
    pub runner: Option<&'a str>,
    pub walk: Arc<dyn Walk>,
}
/// The path of each slot. For one `Memory`, a slot never gets another path.
#[derive(Clone, Default)]
pub struct Names(Vec<Option<Arc<str>>>);
impl Names {
    pub fn get(&self, slot: usize) -> Option<&str> {
        self.0.get(slot)?.as_deref()
    }
    pub fn set(&mut self, slot: usize, name: &str) {
        if self.0.len() <= slot {
            self.0.resize(slot + 1, None);
        }
        self.0[slot] = Some(name.into());
    }
    /// By slot: whether `wanted` takes its name. It sees each name once.
    pub fn having(&self, mut wanted: impl FnMut(&str) -> bool) -> Vec<bool> {
        let names = self.0.iter();
        names
            .map(|name| name.as_deref().is_some_and(&mut wanted))
            .collect()
    }
    pub(super) fn slots(&self) -> impl Iterator<Item = (usize, &str)> {
        (self.0.iter().enumerate()).filter_map(|(slot, name)| Some((slot, name.as_deref()?)))
    }
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }
}
