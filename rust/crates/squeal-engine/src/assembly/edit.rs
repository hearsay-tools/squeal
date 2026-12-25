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
}

/// The second question, about the sources without a namesake alone.
pub(super) enum Bare {
    Local(Pending<Affected>),
    Routed(host::Reply<Affected>),
}

impl WorktreeEngine {
    // Poll after collecting all walks, before fencing discovery. Only mixed
    // edits need another runner call: affected answers for its paths together.
    pub(super) fn edit_cuts(&mut self) -> Result<bool, (usize, ClientError)> {
        for (part, reply) in take(&mut self.scan.affected) {
            let (cut, bare) = self.cut(part, reply);
            self.scan.cuts.insert(part, cut);
            if !bare.is_empty() {
                let budget = self.call_budget(part);
                let call = match &mut self.hosts[part] {
                    Host::Js(host) => host.affected(&bare, budget).map(Bare::Local),
                    Host::Routed(lane) => lane.affected(bare, budget).map(Bare::Routed),
                    _ => unreachable!(),
                };
                self.scan.bare.push((part, call.map_err(|e| (part, e))?));
            }
        }
        while let Some((part, call)) = self.scan.bare.last_mut() {
            let answer = match call {
                Bare::Local(call) => match call.try_take() {
                    None => return Ok(false),
                    Some(Ok(own)) => Some(own),
                    Some(Err(ClientError::Rejected(_))) => None,
                    Some(Err(e)) => return Err((*part, e)),
                },
                // The next call finds out that a lane is lost.
                Bare::Routed(call) => match call.try_take() {
                    None => return Ok(false),
                    Some(answer) => answer.ok(),
                },
            };
            let cut = self.scan.cuts.get_mut(part).unwrap();
            // The aggregate direct set stands in for a missing bare-only answer.
            match answer {
                Some(own) => cut.keep.extend(own.direct),
                None => cut.keep.extend(cut.direct.iter().cloned()),
            }
            self.scan.bare.pop();
        }
        Ok(true)
    }

    fn cut(&self, part: usize, reply: Affected) -> (Cut, Vec<String>) {
        let mut cut = Cut {
            direct: reply.direct.into_iter().collect(),
            readers: reply.transitive.into_iter().collect(),
            keep: HashSet::new(),
        };
        let mut held = HashSet::new();
        let mut tests = HashSet::new();
        let mut reached = HashMap::<&str, Vec<&TestFileRef>>::new();
        for c in &self.scan.closures {
            let f = &c.test_file;
            if self.scan.parts[&f.project] as usize != part {
                continue;
            }
            tests.insert(f.path.as_str());
            let old = self
                .inventory
                .index
                .as_ref()
                .and_then(|i| i.get(&self.ledger, f));
            // Count stored runtime reads as well as a newly resolved import.
            // A declared input alone reaches a file but does not spend a slot.
            let mut reads = false;
            let mut declared = false;
            if let Some(key) = old {
                for path in key.inputs.iter().filter(|p| self.changed.contains(p)) {
                    held.insert(*path);
                    if !key.declared.contains(path)
                        || self.keying.observed_path(&self.ledger, f, *path)
                    {
                        reads = true;
                    } else {
                        declared = true;
                    }
                }
            }
            for path in &c.paths {
                if let Some(id) = self.ledger.paths().lookup(path.as_bytes())
                    && self.changed.contains(&id)
                {
                    held.insert(id);
                    reads = true;
                }
            }
            let runner = cut.direct.contains(f) || cut.readers.contains(f);
            if reads && !runner {
                cut.readers.insert(f.clone());
            }
            if runner || reads || declared {
                reached.entry(&f.path).or_default().push(f);
            }
        }
        let names = namesakes(&tests);
        let mut bare = vec![];
        for change in &self.invalidations {
            let path = change.path.as_str();
            if tests.contains(path)
                || !self
                    .ledger
                    .paths()
                    .lookup(path.as_bytes())
                    .is_some_and(|id| held.contains(&id))
            {
                continue;
            }
            let own = names(path);
            if own.iter().any(|name| reached.contains_key(name)) {
                for name in own {
                    if let Some(files) = reached.get(name) {
                        cut.keep.extend(files.iter().copied().cloned());
                    }
                }
            } else {
                bare.push(path.to_owned());
            }
        }
        if cut.keep.is_empty() && !bare.is_empty() {
            cut.keep.extend(cut.direct.iter().cloned());
            bare.clear();
        }
        (cut, bare)
    }

    // Cut only new edit misses, never a baseline, promotion or group. The flag
    // marks what only a checkout or a pull reached (`Moves`).
    pub(super) fn enqueue_edits(
        &mut self,
        next: &mut Inventory,
        edits: Vec<(TestFileRef, Work, bool)>,
    ) {
        let cuts = take(&mut next.cuts);
        if edits.is_empty() {
            return;
        }
        let size = self.config.policy["tierSize"].as_i64().unwrap() as usize;
        let mut others = vec![];
        for (file, mut work, late) in edits {
            let Some(cut) = cuts.get(&(work.part as usize)) else {
                let origin = if late { Origin::CatchUp } else { Origin::Edit };
                self.scheduler.enqueue(self.now, work, origin);
                continue;
            };
            let direct = cut.direct.contains(&file);
            let distance = if direct {
                Priority::Direct
            } else {
                Priority::Transitive
            };
            work.priority = work.priority.min(distance);
            if late {
                self.scheduler.enqueue(self.now, work, Origin::CatchUp);
                continue;
            }
            let path = self.ledger.paths().lookup(file.path.as_bytes()).unwrap();
            if self.changed.contains(&path) || cut.keep.contains(&file) {
                self.scheduler.enqueue(self.now, work, Origin::Edit);
            } else if direct || cut.readers.contains(&file) {
                others.push((distance, file, work));
            } else {
                self.scheduler.enqueue(self.now, work, Origin::EditCatchUp);
            }
        }
        others.sort_by(|(a, f, x), (b, g, y)| {
            (x.part, a, x.duration_ms.unwrap_or(u64::MAX))
                .cmp(&(y.part, b, y.duration_ms.unwrap_or(u64::MAX)))
                .then_with(|| compare_utf16(&f.project, &g.project))
                .then_with(|| compare_utf16(&f.path, &g.path))
        });
        let mut remaining = vec![size; self.config.hosts.len()];
        for (_, _, work) in others {
            let budget = &mut remaining[work.part as usize];
            let origin = if *budget > 0 {
                *budget -= 1;
                Origin::Edit
            } else {
                Origin::EditCatchUp
            };
            self.scheduler.enqueue(self.now, work, origin);
        }
    }
}

// As in namesakes.ts, prefer siblings, __tests__ and mirrored src trees.
// Only a unique name can match outside those directories.
pub(super) fn namesakes<'a>(tests: &HashSet<&'a str>) -> impl Fn(&str) -> Vec<&'a str> {
    fn split(path: &str) -> Option<(&str, bool)> {
        let (stem, ext) = path.rsplit('/').next()?.rsplit_once('.')?;
        match ext {
            "py" => Some((stem, true)),
            "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" => Some((stem, false)),
            _ => None,
        }
    }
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
            return vec![];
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
        matches
            .iter()
            .copied()
            .filter(|test| {
                matches.len() == 1 || dirs.iter().any(|d| Path::new(test).parent() == Some(d))
            })
            .collect()
    }
}
