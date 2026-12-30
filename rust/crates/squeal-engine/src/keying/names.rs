//! One number for each name of an input. A repository of 2,500 test files
//! has 12,000 names in 1.6 million places, and every pass looks at each
//! place several times (032-548).
use super::{PathId, invalid, path};
use crate::{paths::validate, revision::Ledger};
use squeal_keys::js::compare_utf16;
use std::{collections::HashMap, io, sync::Arc};

/// Valid only within the issuing table. Numeric order is not path order.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(super) struct Name(u32);
impl Name {
    pub fn slot(self) -> usize {
        self.0 as usize
    }
}

struct Row {
    text: Arc<str>,
    listing: bool,
    /// Installed: never an input of a closure.
    package: bool,
}

/// Grows with the names seen, like the path table of the ledger.
#[derive(Default)]
pub(super) struct Names {
    rows: Vec<Row>,
    slots: HashMap<Arc<str>, Name>,
    /// By the spelling of a host, which can differ from the input's name.
    reported: HashMap<Box<str>, Name>,
    /// By path id, and whether the path is a name that a closure can hold.
    ids: Vec<Option<(Name, bool)>>,
    order: Vec<u32>,
    top: Option<Name>,
}

impl Names {
    pub fn add(&mut self, text: &str) -> io::Result<Name> {
        if let Some(&name) = self.slots.get(text) {
            return Ok(name);
        }
        let name = Name(u32::try_from(self.rows.len()).map_err(io::Error::other)?);
        let listing = text.ends_with('/');
        let text: Arc<str> = text.into();
        self.rows.push(Row {
            listing,
            package: !listing
                && (text.starts_with("node_modules/") || text.contains("/node_modules/")),
            text: text.clone(),
        });
        self.slots.insert(text, name);
        Ok(name)
    }
    /// The worktree itself, as a test lists it (`Listing::top`). In a key it
    /// has the text of a glob's `./`, which is another name.
    pub fn top(&mut self) -> io::Result<Name> {
        if let Some(name) = self.top {
            return Ok(name);
        }
        let name = Name(u32::try_from(self.rows.len()).map_err(io::Error::other)?);
        self.rows.push(Row {
            text: "./".into(),
            listing: true,
            package: false,
        });
        Ok(*self.top.insert(name))
    }
    pub fn is_top(&self, name: Name) -> bool {
        self.top == Some(name)
    }
    pub fn reported(&mut self, raw: &str) -> io::Result<Name> {
        if let Some(&name) = self.reported.get(raw) {
            return Ok(name);
        }
        let name = self.add(&normal(raw)?)?;
        self.reported.insert(raw.into(), name);
        Ok(name)
    }
    pub fn of(&mut self, ledger: &Ledger, id: PathId) -> io::Result<(Name, bool)> {
        let slot = id.slot() as usize;
        if let Some(&Some(known)) = self.ids.get(slot) {
            return Ok(known);
        }
        let text = path(ledger, id)?;
        let known = (self.add(text)?, normal(text).is_ok_and(|n| n == text));
        if self.ids.len() <= slot {
            self.ids.resize(slot + 1, None);
        }
        self.ids[slot] = Some(known);
        Ok(known)
    }
    pub fn find(&self, text: &str) -> Option<Name> {
        self.slots.get(text).copied()
    }
    pub fn text(&self, name: Name) -> &str {
        &self.rows[name.0 as usize].text
    }
    pub fn listing(&self, name: Name) -> bool {
        self.rows[name.0 as usize].listing
    }
    pub fn package(&self, name: Name) -> bool {
        self.rows[name.0 as usize].package
    }
    /// Once after the last name of a pass, before `sort`.
    pub fn rank(&mut self) {
        if self.order.len() == self.rows.len() {
            return;
        }
        let mut names: Vec<_> = (0..self.rows.len()).collect();
        names.sort_by(|&a, &b| compare_utf16(&self.rows[a].text, &self.rows[b].text));
        self.order = vec![0; names.len()];
        for (rank, name) in names.into_iter().enumerate() {
            self.order[name] = rank as u32;
        }
    }
    /// As JavaScript sorts the names.
    pub fn sort(&self, names: &mut [Name]) {
        names.sort_unstable_by_key(|n| self.order[n.0 as usize]);
    }
    pub fn count(&self) -> usize {
        self.rows.len()
    }
    pub fn marks(&self) -> Marks {
        Marks(vec![false; self.rows.len()])
    }
    pub fn each<T>(&self) -> Each<T> {
        Each(
            std::iter::repeat_with(Default::default)
                .take(self.rows.len())
                .collect(),
        )
    }
}

/// A set of names.
pub(super) struct Marks(Vec<bool>);
impl Marks {
    /// False if it was in the set.
    pub fn insert(&mut self, name: Name) -> bool {
        let slot = name.0 as usize;
        if self.0.len() <= slot {
            self.0.resize(slot + 1, false);
        }
        !std::mem::replace(&mut self.0[slot], true)
    }
    pub fn contains(&self, name: Name) -> bool {
        self.0.get(name.0 as usize) == Some(&true)
    }
}

/// A value for each name, found once.
pub(super) struct Each<T>(Vec<std::cell::OnceCell<T>>);
impl<T> Each<T> {
    pub fn get(&self, name: Name, find: impl FnOnce() -> io::Result<T>) -> io::Result<&T> {
        let cell = &self.0[name.0 as usize];
        if cell.get().is_none() {
            let _ = cell.set(find()?);
        }
        Ok(cell.get().unwrap())
    }
}

/// Whether a walk names this path, so that a run's read of it adds nothing to
/// the key: `Plan` joins both into one set of names.
pub(crate) fn walks(closure: &squeal_wire::runner::Closure, path: &str) -> bool {
    normal(path).is_ok_and(|p| p == path) && (closure.test_file.path == path || closure.names(path))
}

/// Can the ledger or the listing have this input? A runner can name others, such
/// as a preload by its path outside the worktree. One of them must not end each
/// listing (032-1248).
pub(super) fn nameable(name: &str) -> bool {
    name == "./" || validate(name.strip_suffix('/').unwrap_or(name).as_bytes()).is_ok()
}

pub(super) fn normal(name: &str) -> io::Result<String> {
    let name = name.replace('\\', "/");
    if name.starts_with('/') || name.as_bytes().get(1..3) == Some(b":/") || name.contains('\0') {
        return Err(invalid(format!("invalid input {name:?}")));
    }
    let mut parts = vec![];
    for part in name.split('/') {
        match part {
            "" | "." => (),
            ".." => {
                parts
                    .pop()
                    .ok_or_else(|| invalid(format!("escaping input {name}")))?;
            }
            _ => parts.push(part),
        }
    }
    let path = parts.join("/");
    if name.ends_with('/') {
        return Ok(if path.is_empty() {
            "./".into()
        } else {
            format!("{path}/")
        });
    }
    if path.is_empty() {
        return Err(invalid("empty closure input"));
    }
    Ok(path)
}
