//! One number for each name of an input. A repository of 2,500 test files
//! has 12,000 names in 1.6 million places, and every pass looks at each
//! place several times (032-548).
use super::{Directory, PathId, invalid, marker, path};
use crate::{paths::validate, revision::Ledger};
use squeal_keys::js::compare_utf16;
use std::{
    collections::{HashMap, HashSet},
    io,
    sync::Arc,
};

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
    /// By path id, the listing of this folder.
    folders: Vec<Option<Name>>,
    /// The place of each name as JavaScript sorts them, and the name at each.
    order: Vec<u32>,
    sorted: Vec<Name>,
    top: Option<Name>,
    /// Folders that took the place of the names below them in the record of the
    /// store (032-1418). A result from before can be at a key that says "the
    /// folder is there" and rests on one of these names, which was missing.
    pub stand_ins: HashSet<Box<str>>,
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
    /// What `marker` says, as a name.
    pub fn folder(&mut self, ledger: &Ledger, dir: Directory) -> io::Result<Name> {
        let Some(id) = dir else {
            return self.add(&marker(ledger, dir)?);
        };
        let slot = id.slot() as usize;
        if let Some(&Some(known)) = self.folders.get(slot) {
            return Ok(known);
        }
        let name = self.add(&marker(ledger, dir)?)?;
        if self.folders.len() <= slot {
            self.folders.resize(slot + 1, None);
        }
        self.folders[slot] = Some(name);
        Ok(name)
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
        let mut names: Vec<_> = (0..self.rows.len() as u32).map(Name).collect();
        names.sort_by(|&a, &b| compare_utf16(self.text(a), self.text(b)));
        self.order = vec![0; names.len()];
        for (rank, name) in names.iter().enumerate() {
            self.order[name.slot()] = rank as u32;
        }
        self.sorted = names;
    }
    /// As JavaScript sorts the names, each once. `bits` is empty, and is so again
    /// after it. To mark the places and read them in their order takes a fifth of
    /// the time of a sort, unless there are few names.
    pub fn sort(&self, names: &mut Vec<Name>, bits: &mut Vec<u64>) {
        let words = self.order.len().div_ceil(64);
        if names.len() < words / 8 {
            names.sort_unstable_by_key(|n| self.order[n.slot()]);
            names.dedup();
            return;
        }
        bits.resize(words, 0);
        for name in names.drain(..) {
            let at = self.order[name.slot()];
            bits[at as usize / 64] |= 1 << (at % 64);
        }
        for (word, bits) in bits.iter_mut().enumerate() {
            let mut left = std::mem::take(bits);
            while left != 0 {
                names.push(self.sorted[word * 64 + left.trailing_zeros() as usize]);
                left &= left - 1;
            }
        }
    }
    pub fn count(&self) -> usize {
        self.rows.len()
    }
    pub fn marks(&self) -> Marks {
        Marks(vec![false; self.rows.len()])
    }
    pub fn mine(&self) -> Mine {
        Mine {
            seen: vec![0; self.rows.len()],
            file: 0,
        }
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

/// The names of one file after the other. It forgets them without a look at each.
pub(super) struct Mine {
    /// By name: the last file that has it.
    seen: Vec<u32>,
    file: u32,
}
impl Mine {
    pub fn next(&mut self) {
        self.file += 1;
    }
    /// False if the file had it.
    pub fn insert(&mut self, name: Name) -> bool {
        if self.seen.len() <= name.slot() {
            self.seen.resize(name.slot() + 1, 0);
        }
        std::mem::replace(&mut self.seen[name.slot()], self.file) != self.file
    }
    pub fn contains(&self, name: Name) -> bool {
        self.seen.get(name.slot()) == Some(&self.file)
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

#[test]
fn both_ways_to_sort_give_each_name_once_in_the_order_of_javascript() {
    let mut table = Names::default();
    // Not the order of the bytes: a surrogate comes before U+E000.
    let text = |i: usize| ["b", "a/", "\u{e000}", "\u{10000}", "Z"][i % 5].repeat(1 + i % 7);
    let all: Vec<_> = (0..4000)
        .map(|i| format!("{}{}", text(i), i * 7919 % 4001))
        .collect();
    let all: Vec<_> = all.iter().map(|n| table.add(n).unwrap()).collect();
    table.rank();
    let mut bits = vec![];
    for (count, step) in [
        (0, 1),
        (1, 1),
        (5, 799),
        (7, 531),
        (8, 400),
        (900, 3),
        (4000, 1),
    ] {
        let mut names: Vec<_> = (0..count)
            .map(|i| all[(i * step + 1) % all.len()])
            .collect();
        names.extend_from_within(..count / 2);
        let mut wanted = names.clone();
        wanted.sort_by(|&a, &b| compare_utf16(table.text(a), table.text(b)));
        wanted.dedup();
        table.sort(&mut names, &mut bits);
        assert_eq!(names, wanted, "{count}");
        assert!(bits.iter().all(|&word| word == 0));
    }
}
