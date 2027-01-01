//! 011 C4 step 4. Runner reach belongs to one scan and its inventory ack.
use super::*;
use squeal_keys::js::compare_utf16;
use squeal_scheduler::{Origin, Priority, Work};
use squeal_wire::{
    ClientError,
    runner::{Affected, Pending},
};
use std::mem::take;

pub(super) struct Cut {
    direct: HashSet<TestFileRef>,
    readers: HashSet<TestFileRef>,
    keep: HashSet<TestFileRef>,
    /// The tests that have the name of a source and load it. They go first.
    named: HashSet<TestFileRef>,
    /// The settings say that these need a changed path.
    declared: HashSet<TestFileRef>,
    /// The same for the edits since the start alone, if files changed before it
    /// too. A test of theirs is not the edit's own for that (032-1000).
    fresh: Option<Box<Cut>>,
}

/// A miss for `enqueue_edits`.
pub(super) struct Miss {
    pub file: TestFileRef,
    pub work: Work,
    /// Only a checkout or a pull reached it (`Moves`, `Earlier`).
    pub late: bool,
    /// It names files that changed before the start, beside those of an edit
    /// since. Says whether these alone would be catch-up.
    pub before: Option<bool>,
}

/// A question of its own to a runner: about the sources without a namesake
/// alone, or after a list that came without an answer.
pub(super) enum Bare {
    Local(Pending<Affected>),
    Routed(host::Reply<Affected>),
}

impl Cut {
    fn of(&mut self, fresh: bool) -> &mut Self {
        if !fresh {
            return self;
        }
        self.fresh.as_mut().expect("asked about with it")
    }

    fn distance(&self, file: &TestFileRef) -> Priority {
        if self.named.contains(file) {
            Priority::Edited
        } else if self.direct.contains(file) {
            Priority::Direct
        } else {
            Priority::Transitive
        }
    }
}

impl Bare {
    /// Outer None: no reply yet. Inner None: the runner has no answer.
    fn try_take(&mut self) -> Option<Result<Option<Affected>, ClientError>> {
        match self {
            Bare::Local(call) => Some(match call.try_take()? {
                Ok(own) => Ok(Some(own)),
                Err(ClientError::Rejected(_)) => Ok(None),
                Err(e) => Err(e),
            }),
            // The next call finds out that a lane is lost.
            Bare::Routed(call) => Some(Ok(call.try_take()?.ok())),
        }
    }
}

impl WorktreeEngine {
    /// The first list after a start, and one that a runner made anew, says
    /// nothing about what the edits before it reach (032-761).
    fn ask_late(&mut self) -> Result<bool, (usize, ClientError)> {
        if self.scan.late.is_none() {
            if !self.scan.left_out {
                // What came before a first part is asked about too.
                self.restore_first();
            }
            let paths = self.names(&self.changed);
            let mut calls = vec![];
            let asks = !paths.is_empty() && !self.scan.left_out && self.kit.is_none();
            // What this scan was told, and answered. The end of an earlier
            // listing took the edits before it off that list, and a module that
            // is only to be read again is no edit (032-1000).
            let told = scan::edited(&self.invalidations);
            let all = paths.iter().all(|p| told.contains(p));
            let same = all && told.iter().all(|p| paths.contains(p));
            let fresh = self.fresh_edits().map(|fresh| self.names(&fresh));
            for part in (0..self.hosts.len()).filter(|_| asks) {
                match &self.hosts[part] {
                    Host::Js(_) => (),
                    Host::Routed(lane) if lane.native.is_none() => (),
                    _ => continue,
                }
                if let Some(fresh) = &fresh {
                    if let Some(reply) = self.reach(part, fresh) {
                        self.scan.fresh.insert(part, reply);
                    } else {
                        let call = self.ask_reach(part, fresh.clone());
                        calls.push((part, true, call.map_err(|e| (part, e))?));
                    }
                }
                let answered = self.scan.affected.contains_key(&part);
                if answered && same {
                    continue;
                }
                if let Some(reply) = self.reach(part, &paths) {
                    self.scan.affected.insert(part, reply);
                    continue;
                }
                if answered && all {
                    continue;
                }
                let call = self.ask_reach(part, paths.clone());
                calls.push((part, false, call.map_err(|e| (part, e))?));
            }
            self.scan.late = Some(calls);
        }
        let late = self.scan.late.as_mut().unwrap();
        while let Some((part, fresh, call)) = late.last_mut() {
            match call.try_take() {
                None => return Ok(false),
                Some(Ok(Some(reply))) if *fresh => _ = self.scan.fresh.insert(*part, reply),
                Some(Ok(Some(reply))) => _ = self.scan.affected.insert(*part, reply),
                // Without an answer every file that they reach is an edit's work.
                Some(Ok(None)) => (),
                Some(Err(e)) => return Err((*part, e)),
            }
            late.pop();
        }
        Ok(true)
    }

    /// The edits since the start, if files changed before it too.
    fn fresh_edits(&self) -> Option<HashSet<PathId>> {
        let edits = self.changed.iter().filter(|p| !self.earlier.contains(p));
        let edits: HashSet<_> = edits.copied().collect();
        (!edits.is_empty() && edits.len() < self.changed.len()).then_some(edits)
    }

    fn names(&self, paths: &HashSet<PathId>) -> Vec<String> {
        let paths = paths.iter();
        let names = paths.filter_map(|&p| str::from_utf8(self.ledger.paths().resolve(p)?).ok());
        let mut names: Vec<_> = names.map(str::to_owned).collect();
        names.sort_unstable();
        names
    }

    /// What the walks of this scan say. It has one of every file.
    fn reach(&self, part: usize, paths: &[String]) -> Option<Affected> {
        let own = |project: &str| self.scan.parts[project] as usize == part;
        let walks = self.scan.closures.iter();
        let walks = walks.filter(|c| own(&c.test_file.project));
        scan::reach(walks, &self.scan.environments, paths)
    }

    fn ask_reach(&mut self, part: usize, paths: Vec<String>) -> Result<Bare, ClientError> {
        let budget = self.call_budget(part);
        match &mut self.hosts[part] {
            Host::Js(host) => host.affected(&paths, budget).map(Bare::Local),
            Host::Routed(lane) => lane.affected(paths, budget).map(Bare::Routed),
            _ => unreachable!(),
        }
    }

    // Poll after collecting all walks, before fencing discovery. Only mixed
    // edits need another runner call: affected answers for its paths together.
    pub(super) fn edit_cuts(&mut self) -> Result<bool, (usize, ClientError)> {
        if !self.ask_late()? {
            return Ok(false);
        }
        let mut own = take(&mut self.scan.fresh);
        for (part, reply) in take(&mut self.scan.affected) {
            let (mut cut, bare) = self.cut(part, reply, &self.changed);
            let mut asks = vec![(false, bare)];
            if let Some(own) = own.remove(&part)
                && let Some(edits) = self.fresh_edits()
            {
                let (own, bare) = self.cut(part, own, &edits);
                cut.fresh = Some(own.into());
                asks.push((true, bare));
            }
            self.scan.cuts.insert(part, cut);
            for (fresh, bare) in asks {
                if bare.is_empty() {
                    continue;
                }
                if let Some(own) = self.reach(part, &bare) {
                    let cut = self.scan.cuts.get_mut(&part).unwrap();
                    cut.of(fresh).keep.extend(own.direct);
                    continue;
                }
                let call = self.ask_reach(part, bare);
                let call = call.map_err(|e| (part, e))?;
                self.scan.bare.push((part, fresh, call));
            }
        }
        while let Some((part, fresh, call)) = self.scan.bare.last_mut() {
            let answer = match call.try_take() {
                None => return Ok(false),
                Some(answer) => answer.map_err(|e| (*part, e))?,
            };
            let cut = self.scan.cuts.get_mut(part).unwrap().of(*fresh);
            // The aggregate direct set stands in for a missing bare-only answer.
            match answer {
                Some(own) => cut.keep.extend(own.direct),
                None => cut.keep.extend(cut.direct.iter().cloned()),
            }
            self.scan.bare.pop();
        }
        Ok(true)
    }

    fn cut(&self, part: usize, reply: Affected, changed: &HashSet<PathId>) -> (Cut, Vec<String>) {
        let mut cut = Cut {
            direct: reply.direct.into_iter().collect(),
            readers: reply.transitive.into_iter().collect(),
            keep: HashSet::new(),
            named: HashSet::new(),
            declared: HashSet::new(),
            fresh: None,
        };
        let mut held = HashSet::new();
        let mut tests = HashSet::new();
        let mut reached = HashMap::<&str, Vec<&TestFileRef>>::new();
        let folders = crate::keying::changes::folders(&self.ledger, changed);
        for c in &self.scan.closures {
            let f = &c.test_file;
            if self.scan.parts[&f.project] as usize != part {
                continue;
            }
            tests.insert(f.path.as_str());
            let old = self.first.known(&self.inventory, &self.ledger, f);
            // Count stored runtime reads as well as a newly resolved import.
            // A declared input alone reaches a file but does not spend a slot.
            let mut reads = false;
            let mut declared = false;
            // It lists a folder that a file came into or left. If its key moved,
            // the edit reaches it, but it does not load that file.
            let mut lists = false;
            if let Some(key) = old {
                lists =
                    key.top.is_some() || key.listings.iter().any(|(dir, _)| folders.contains(dir));
                for path in key.inputs.iter().filter(|p| changed.contains(p)) {
                    held.insert(*path);
                    if self.reads(key, f, *path) {
                        reads = true;
                    } else {
                        declared = true;
                    }
                }
            } else {
                // No key yet. What a run before this start read is known.
                let read = self.keying.observed_of(&self.ledger, f, changed);
                reads |= !read.is_empty();
                held.extend(read);
            }
            for path in &c.paths {
                if let Some(id) = self.ledger.paths().lookup(path.as_bytes())
                    && changed.contains(&id)
                {
                    held.insert(id);
                    reads = true;
                }
            }
            let runner = cut.direct.contains(f) || cut.readers.contains(f);
            if (reads || lists) && !runner {
                cut.readers.insert(f.clone());
            }
            if declared {
                cut.declared.insert(f.clone());
            }
            if runner || reads || declared {
                reached.entry(&f.path).or_default().push(f);
            }
        }
        let names = namesakes(&tests);
        let mut bare = vec![];
        let sources = held
            .iter()
            .filter_map(|&p| str::from_utf8(self.ledger.paths().resolve(p)?).ok());
        let mut sources: Vec<_> = sources.filter(|p| !tests.contains(p)).collect();
        sources.sort_unstable();
        for path in sources {
            let (own, all) = names(path);
            let loads = |names: &[&str]| -> Vec<TestFileRef> {
                let files = names.iter().filter_map(|name| reached.get(name));
                files.flatten().copied().cloned().collect()
            };
            let own = loads(&own);
            if own.is_empty() {
                // None is surely its own, so every direct importer stays.
                bare.push(path.to_owned());
                cut.named.extend(loads(&all));
            } else {
                cut.named.extend(own.iter().cloned());
                cut.keep.extend(own);
            }
        }
        if cut.keep.is_empty() && !bare.is_empty() {
            cut.keep.extend(cut.direct.iter().cloned());
            bare.clear();
        }
        (cut, bare)
    }

    /// Not only because the settings say that this file needs it.
    pub(super) fn reads(
        &self,
        key: &crate::keying::FileKey,
        file: &TestFileRef,
        path: PathId,
    ) -> bool {
        // No run records what the walk has already.
        let walked = |i: &crate::keying::Imports| i.path == path;
        !key.declared.contains(&path)
            || key.imports.iter().flat_map(|i| i.iter()).any(|i| walked(i))
            || self.keying.observed_path(&self.ledger, file, path)
    }

    // Cut only edit misses, never a promotion or group.
    pub(super) fn enqueue_edits(&mut self, next: &mut Inventory, edits: Vec<Miss>) {
        let cuts = take(&mut next.cuts);
        if edits.is_empty() {
            return;
        }
        let size = self.config.policy["tierSize"].as_i64().unwrap() as usize;
        let since = self.fresh_edits();
        let mut others = vec![];
        let mut importers = vec![];
        let mut behind = vec![];
        for miss in edits {
            let Miss {
                file,
                mut work,
                late,
                before,
            } = miss;
            let Some(whole) = cuts.get(&(work.part as usize)) else {
                // These runners do not say what a file loads.
                let mute = matches!(
                    self.hosts.get(work.part as usize),
                    Some(Host::Pytest(_) | Host::Container(_))
                );
                let path = self.ledger.paths().lookup(file.path.as_bytes());
                let own = path.is_some_and(|p| self.changed.contains(&p));
                if mute && !late && !own {
                    importers.push((file, work));
                    continue;
                }
                let origin = if late { Origin::CatchUp } else { Origin::Edit };
                self.scheduler.enqueue(self.now, work, origin);
                continue;
            };
            // What an edit since the start reaches has its place by that alone.
            let own = whole.fresh.as_deref().zip(since.as_ref());
            let own = own.filter(|_| !late && !work.older);
            let (cut, changed) = own.unwrap_or((whole, &self.changed));
            let path = self.ledger.paths().lookup(file.path.as_bytes()).unwrap();
            let distance = cut.distance(&file);
            if own.is_some() && work.priority == Priority::Edited && !changed.contains(&path) {
                work.priority = distance;
            }
            work.priority = work.priority.min(distance);
            if late {
                self.scheduler.enqueue(self.now, work, Origin::CatchUp);
                continue;
            }
            // Nobody edits now what changed before the start, so its rest waits
            // for no quiet moment (TS `baseline`).
            let held = whole.keep.contains(&file) || self.changed.contains(&path);
            let rest = if own.is_some() && before == Some(false) && held {
                Rest::Older
            } else if work.older || (own.is_some() && before.is_some()) {
                Rest::Origin(Origin::CatchUp)
            } else {
                Rest::Origin(Origin::EditCatchUp)
            };
            let kept = cut.keep.contains(&file);
            if changed.contains(&path) || (kept && cut.named.contains(&file)) {
                self.scheduler.enqueue(self.now, work, Origin::Edit);
                continue;
            }
            if kept {
                importers.push((file, work));
                continue;
            }
            // Whether it reads a changed path, or only settings name one for it.
            // Its last run can have found out that it reads the path.
            let mut reached = cut.declared.contains(&file).then_some(false);
            if cut.direct.contains(&file) || cut.readers.contains(&file) {
                reached = Some(true);
            } else if let Some(key) = next.index.as_ref().unwrap().get(&self.ledger, &file) {
                for &path in key.inputs.iter().filter(|p| changed.contains(p)) {
                    reached = reached.max(Some(self.reads(key, &file, path)));
                }
            }
            match reached {
                Some(true) => others.push((distance, file, work, rest)),
                Some(false) => behind.push((file, work, rest)),
                // Its key moved beside the edit, or a setting brought the file
                // back. Nobody waits for that (032-760), and it for no quiet.
                None => self.scheduler.enqueue(self.now, work, Origin::Backlog),
            }
        }
        others.sort_by(|(a, f, x, _), (b, g, y, _)| {
            (x.part, a, x.duration_ms.unwrap_or(u64::MAX))
                .cmp(&(y.part, b, y.duration_ms.unwrap_or(u64::MAX)))
                .then_with(|| compare_utf16(&f.project, &g.project))
                .then_with(|| compare_utf16(&f.path, &g.path))
        });
        // What changed before the start takes no place of an edit made now.
        let mut remaining = vec![[size; 2]; self.config.hosts.len()];
        for (_, file, work, rest) in others {
            let budget = &mut remaining[work.part as usize][usize::from(work.older)];
            if *budget > 0 {
                *budget -= 1;
                self.scheduler.enqueue(self.now, work, Origin::Edit);
            } else {
                behind.push((file, work, rest));
            }
        }
        for (file, mut work, rest) in behind {
            match rest {
                Rest::Origin(origin) => self.scheduler.enqueue(self.now, work, origin),
                // As without the edit, and after what the edit reaches.
                Rest::Older => {
                    let whole = &cuts[&(work.part as usize)];
                    work.older = true;
                    work.priority = work.priority.min(whole.distance(&file));
                    importers.push((file, work));
                }
            }
        }
        // None has the name of what changed, and there can be a thousand: the
        // first ones run as an edit's do, the rest shares runs (032-907).
        importers.sort_by(|(f, x), (g, y)| {
            (x.part, x.priority, x.duration_ms.unwrap_or(u64::MAX))
                .cmp(&(y.part, y.priority, y.duration_ms.unwrap_or(u64::MAX)))
                .then_with(|| compare_utf16(&f.project, &g.project))
                .then_with(|| compare_utf16(&f.path, &g.path))
        });
        let mut first = vec![[size; 2]; self.config.hosts.len()];
        for (_, mut work) in importers {
            let left = &mut first[work.part as usize][usize::from(work.older)];
            work.many = *left == 0;
            *left = left.saturating_sub(1);
            self.scheduler.enqueue(self.now, work, Origin::Edit);
        }
    }
}

/// Where a test goes that has no place among an edit's first ones.
enum Rest {
    Origin(Origin),
    /// To the tests of what changed before the start: they are its own.
    Older,
}

/// The name of a source without its extension, and whether it is Python.
fn split(path: &str) -> Option<(&str, bool)> {
    let (stem, ext) = path.rsplit('/').next()?.rsplit_once('.')?;
    match ext {
        "py" => Some((stem, true)),
        "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" => Some((stem, false)),
        _ => None,
    }
}
pub(super) fn is_source(path: &str) -> bool {
    split(path).is_some()
}

// As in namesakes.ts, prefer siblings, __tests__ and mirrored src trees.
// Only a unique name can match outside those directories. Beside these: all
// tests of that name, wherever they are.
pub(super) fn namesakes<'a>(
    tests: &HashSet<&'a str>,
) -> impl Fn(&str) -> (Vec<&'a str>, Vec<&'a str>) {
    let mut by_name = HashMap::<_, Vec<&str>>::new();
    for &test in tests {
        let Some((stem, python)) = split(test) else {
            continue;
        };
        let name = if python {
            stem.strip_prefix("test_")
                .or_else(|| stem.strip_suffix("_test"))
        } else {
            stem.strip_suffix(".test")
                .or_else(|| stem.strip_suffix(".spec"))
                .or_else(|| (test.rsplit('/').nth(1) == Some("__tests__")).then_some(stem))
        };
        if let Some(name) = name.filter(|s| !s.is_empty()) {
            by_name.entry((name, python)).or_default().push(test);
        }
    }
    move |source| {
        let Some(matches) = split(source)
            .filter(|k| k.0 != "index")
            .and_then(|k| by_name.get(&k))
        else {
            return Default::default();
        };
        let dir = Path::new(source).parent().unwrap();
        let mut dirs = vec![dir.to_owned(), dir.join("__tests__")];
        if let Some(src) = dir.ancestors().filter(|p| p.ends_with("src")).last() {
            for tree in ["test", "tests"] {
                dirs.push(
                    src.with_file_name(tree)
                        .join(dir.strip_prefix(src).unwrap()),
                );
            }
        }
        let near = |test: &&str| dirs.iter().any(|d| Path::new(test).parent() == Some(d));
        let own = matches.iter().copied();
        let own = own.filter(|test| matches.len() == 1 || near(test));
        (own.collect(), matches.clone())
    }
}
