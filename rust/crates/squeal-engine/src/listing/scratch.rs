//! 032-526. Most scratch needs absence both at launch and at settlement.
//! 032-1136 also accepts a verified read of an ignored output. See NOTES.md.
use super::{Listing, git, inspect::Entry, inspect::Root, path};
use crate::{
    paths::{PathId, validate},
    revision::{Content, Ledger},
};
use rustix::fs;
use squeal_json::Value;
use squeal_store::repos::TestFileRef;
use std::{
    collections::{HashMap, HashSet},
    io,
    os::fd::OwnedFd,
    path::{Path, PathBuf},
};

/// The paths each test file made or verified itself.
#[derive(Default)]
pub(crate) struct Scratch {
    pub files: HashMap<TestFileRef, HashMap<String, Own>>,
    /// What each file read that is no change if it stays as it was.
    pub unmoved: HashMap<TestFileRef, Unmoved>,
    /// What each knows of the folders around what it made, if the row says all of it
    /// (032-1424).
    pub beside: HashMap<TestFileRef, HashSet<PathBuf>>,
    /// The run was on another machine, so nothing of this was written here.
    pub(super) there: bool,
    /// If so, what it says that it wrote there, also what is not its own.
    pub(super) wrote: Vec<PathBuf>,
}

/// A name that the run made or did not find.
pub(crate) struct Own {
    /// Its topmost part that was missing at launch: the directory `tmp` of
    /// `tmp/f` must be gone too, or the next run differs.
    pub top: PathBuf,
    /// A verified regular file may stay, and a folder that the run named by chance: no
    /// later run asks for that name (032-1424). A removed folder must stay gone.
    pub may_stay: bool,
    /// What is an input for this name, if the next run can ask for it again and
    /// nothing says that this run made it (032-784): the folder that it would
    /// be in, which nothing has now either, or else the name itself. For a
    /// `missed` name it is `top`, since the names below can be new each time. For
    /// a verified file it is the folder that it lies in: the write says that this
    /// one is there, and nothing else of it (032-1324).
    pub input: Option<String>,
    /// A load looked for it and it was not there (032-886), so it says nothing
    /// about who writes here.
    pub missed: bool,
    /// It is `missed`, and this file asked for `top` in another way too. It can
    /// have found it, so `input` is no name of its own (032-1073). Of a run
    /// elsewhere, a listing that would have shown it counts too.
    pub asked: bool,
    /// The run saw itself make `top`, which still stands. It is no input: with a new
    /// name each time no key would ever hold. `outcomes/left.rs` says if it may stay.
    pub made: bool,
}

/// Why a reported path may be the run's own.
enum Kind {
    /// (B) It is in `rewritten`. A folder there whose names the run did not ask
    /// for is `unlisted`.
    /// `verified`: the folder that stays an input for it.
    Rewritten {
        unlisted: bool,
        verified: Option<PathBuf>,
    },
    /// (A) It lies below a folder in `written`, or no later run asks for it.
    /// `again`: the part of it that a later run can ask for, for all that the
    /// report says.
    Below { again: Option<PathBuf> },
    /// Of a run elsewhere: it holds a random part that this run made up, so nobody
    /// but the run can have made it there (032-1220), or it lies in a folder that
    /// the run saw itself make (032-1308). `again` as above.
    Made { again: Option<PathBuf> },
    /// A load looked for it, and it was not there (032-886). `again` as above.
    Missed { again: Option<PathBuf> },
}

/// The topmost folder of `name` that is one of `random`, or `name` itself.
fn by_chance<'a>(name: &'a str, random: &HashSet<&Path>) -> Option<&'a Path> {
    let parts = Path::new(name).ancestors();
    parts.filter(|dir| random.contains(dir)).last()
}

/// `name` up to its first random part.
fn fixed<'a>(name: &'a str, random: &HashSet<&Path>) -> Option<&'a Path> {
    by_chance(name, random).map_or(Some(Path::new(name)), Path::parent)
}

/// True only for what is proved gone. An error is no proof.
pub(crate) fn gone(root: &Path, rel: &Path) -> bool {
    Root::open(root)
        .and_then(|root| root.inspect(rel))
        .is_ok_and(|entry| matches!(entry, Entry::Missing))
}

/// True only for what is proved to be a folder there.
pub(crate) fn is_folder(root: &Path, rel: &Path) -> bool {
    Root::open(root)
        .and_then(|root| root.inspect(rel))
        .is_ok_and(|entry| matches!(entry, Entry::Directory(_)))
}

/// Is the project's `name` what a load looked for on its way to a module that
/// this run found at `/name` (`outside`, 032-880), or that it meant there, also
/// if it did not load (`sought`, 032-1337)? The ending can differ: beside
/// `/tmp/m.mjs` it asks for `tmp/m.mts` and `tmp/m/index.js`.
fn on_the_way(name: &str, outside: &[&str], root: Option<&str>) -> bool {
    // RuntimeImports.#targets joins the absolute URL path to the Vitest
    // project's root. Only undo that join for comparison: the learned input
    // and every check of absence still use the full worktree path.
    let name = match root {
        None | Some(".") => name,
        Some(dir) => {
            let Some(relative) = name.strip_prefix(dir).and_then(|p| p.strip_prefix('/')) else {
                return false;
            };
            relative
        }
    };
    outside.iter().any(|file| {
        let stem = Path::new(file).with_extension("");
        let path = format!("/{name}");
        let rest = stem.to_str().and_then(|stem| path.strip_prefix(stem));
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '/']))
    })
}

/// The parts of `names` that a listing of this run would have shown it.
fn listed(row: &Value, names: &HashSet<&str>) -> Vec<PathBuf> {
    let of = |field| strings(row, field).map(|p| fold(Path::new(p)));
    let (one, all): (HashSet<_>, Vec<_>) = (of("directories").collect(), of("recursive").collect());
    let parts = names.iter().flat_map(|p| Path::new(p).ancestors());
    let shown = |dir: &Path| one.contains(dir) || all.iter().any(|top| dir.starts_with(top));
    let parts = parts.map(fold).filter(|p| p.parent().is_some_and(shown));
    parts.collect()
}

fn strings<'a>(row: &'a Value, field: &str) -> impl Iterator<Item = &'a str> {
    let items = row.get(field).and_then(Value::as_array);
    items.into_iter().flatten().filter_map(Value::as_str)
}

impl Listing {
    /// Tracked and untracked files of the last pass, also deleted ones.
    pub(crate) fn members(&self) -> impl Iterator<Item = PathId> + '_ {
        let names = self.names.iter();
        names.flat_map(|n| n.members.ids.iter().copied())
    }

    /// The verified local rewrites (032-1136), plus the reported paths
    /// that did not exist at launch and that the stable
    /// leaves out: (B) one the run both read and wrote (`rewritten`), or
    /// (A) one git ignores below a directory the run wrote (`written`). A name
    /// two files of this report claim is no file's own. Also those that no load
    /// of the run found (`absent`). `project` gives whether this file's runner
    /// reports only loads, and the Vitest root if known.
    pub(crate) fn scratch<'a>(
        &self,
        ledger: &Ledger,
        launch: &Launch,
        rows: &[Value],
        local: bool,
        project: impl Fn(&TestFileRef) -> (bool, Option<&'a str>),
    ) -> io::Result<Scratch> {
        let mut claims = vec![];
        let mut asked = vec![];
        let mut other = HashMap::<_, HashSet<_>>::new();
        let mut chance = HashMap::new();
        let mut beside = HashMap::new();
        for row in rows {
            let Some(file) = TestFileRef::from_json(&row["testFile"]) else {
                continue;
            };
            let new = unseen(ledger, row);
            asked.extend(new.iter().map(|&p| (file.clone(), p)));
            let mut seen = HashSet::new();
            // The report names no listing of a folder that the run also wrote.
            let (loads, root) = project(&file);
            let verified: HashSet<_> = strings(row, "verifiedScratch").collect();
            let unlisted: HashSet<_> = strings(row, "unlisted").collect();
            // No later run asks for a name that holds a random part of this one,
            // and nobody else can have made it.
            let random: HashSet<_> = strings(row, "temporary").map(Path::new).collect();
            // Nothing had these where the run took place. Another run can find such a
            // name there, so what the lane reports of it stays an input (032-1308).
            let anew: HashSet<_> = strings(row, "made").map(Path::new).collect();
            let made = anew.iter().copied();
            let made: HashSet<_> = made.filter(|dir| !launch.used_there(dir)).collect();
            // Else the run can have seen what an earlier one left beside it, and the row
            // does not say so.
            let unshown = row.get("unshown").and_then(Value::as_bool) == Some(true);
            if local && !loads && unshown && !random.is_empty() {
                chance.insert(file.clone(), (random.clone(), anew.clone()));
            }
            if local
                && !loads
                && !anew.is_empty()
                && let Some(names) = row.get("beside").and_then(Value::as_array)
            {
                let names = names.iter().filter_map(Value::as_str);
                let names: HashSet<_> = names.map(|p| fold(Path::new(p))).collect();
                beside.insert(file.clone(), (anew.clone(), names));
            }
            let its = |p: &str, fixed: Option<&Path>| {
                let name = Path::new(p);
                fixed != Some(name) || name.ancestors().any(|dir| made.contains(dir))
            };
            // The run made no such folder itself: it can have a new name each time.
            let lies_in = |p: &str| {
                let its = |dir: &Path| random.contains(dir) || anew.contains(dir);
                let mut dirs = Path::new(p).ancestors().skip(1);
                let dir = dirs.find(|dir| !dir.ancestors().any(its));
                dir.unwrap_or(Path::new("")).to_owned()
            };
            for p in strings(row, "rewritten") {
                if seen.insert(p) {
                    let fixed = fixed(p, &random);
                    let kind = match launch.there {
                        Some(_) if its(p, fixed) => Kind::Made {
                            // No input if it wrote this very name, as after a run here.
                            again: (fixed.filter(|&part| !loads && part != Path::new(p)))
                                .map(Path::to_owned),
                        },
                        _ => Kind::Rewritten {
                            unlisted: unlisted.contains(p),
                            verified: (local && !loads && verified.contains(p)).then(|| lies_in(p)),
                        },
                    };
                    claims.push((file.clone(), p, kind));
                }
            }
            let written: HashSet<_> = strings(row, "written").map(Path::new).collect();
            let absent: HashSet<_> = strings(row, "absent").collect();
            if !absent.is_empty() {
                let names = strings(row, "paths").filter(|p| !absent.contains(p));
                let mut names: HashSet<_> = names.map(|p| fold(Path::new(p))).collect();
                if launch.there.is_some() {
                    names.extend(listed(row, &absent));
                }
                other.insert(file.clone(), names);
            }
            let outside = strings(row, "outside").chain(strings(row, "sought"));
            let outside: Vec<_> = outside.collect();
            for p in new.into_iter().filter(|p| absent.contains(p)) {
                // Of a run elsewhere nothing here tells who made a name there.
                let counts = launch.there.is_none() || on_the_way(p, &outside, root);
                if counts && seen.insert(p) {
                    let again = fixed(p, &random).map(Path::to_owned);
                    claims.push((file.clone(), p, Kind::Missed { again }));
                }
            }
            if written.is_empty() && random.is_empty() {
                continue;
            }
            // What was loaded was there, so something made it during the run.
            let there: HashSet<_> = strings(row, "modules").collect();
            for p in strings(row, "paths").chain(strings(row, "directories")) {
                let mut dirs = Path::new(p).ancestors().skip(1);
                let fixed = fixed(p, &random);
                let own = dirs.any(|dir| written.contains(dir)) || fixed != Some(Path::new(p));
                if own && seen.insert(p) {
                    let again = fixed.filter(|_| !loads && !there.contains(p));
                    let again = again.map(Path::to_owned);
                    let kind = match launch.there {
                        Some(_) if its(p, fixed) => Kind::Made { again },
                        _ => Kind::Below { again },
                    };
                    claims.push((file.clone(), p, kind));
                }
            }
        }
        let mut writers = HashMap::new();
        for (_, p, kind) in &claims {
            if !matches!(kind, Kind::Missed { .. }) {
                *writers.entry(fold(Path::new(p))).or_insert(0) += 1;
            }
        }
        // Of a run elsewhere nothing here says what stood there. A name that nobody
        // else can have needs no such proof (032-1220).
        let mut wrote = vec![];
        if launch.there.is_some() {
            wrote.extend(writers.keys().cloned());
            claims.retain(|(_, _, kind)| matches!(kind, Kind::Missed { .. } | Kind::Made { .. }));
            asked.clear();
        }
        if claims.is_empty() && asked.is_empty() {
            return Ok(Scratch {
                there: launch.there.is_some(),
                wrote,
                ..Scratch::default()
            });
        }
        let stood = Stood::new(ledger, launch)?;
        let root = Root::open(&self.repo.root)?;
        let mut input = vec![];
        let mut own = vec![];
        let mut unmoved = HashMap::<_, Unmoved>::new();
        for claim in claims {
            let (_, p, kind) = &claim;
            let rel = Path::new(p);
            if validate(p.as_bytes()).is_err() {
                continue;
            }
            if let Kind::Rewritten { unlisted, .. } = kind
                && stood.folder(rel)
            {
                if *unlisted {
                    let of = unmoved.entry(claim.0.clone()).or_default();
                    of.folders.insert(p.to_string());
                }
                continue;
            }
            let writers = writers.get(&fold(rel)).copied().unwrap_or(0);
            let entry = root.inspect(rel)?;
            if writers > 1 || matches!(entry, Entry::Outside) {
                continue;
            }
            let (random, anew) = chance.get(&claim.0).map(|(r, a)| (r, a)).unzip();
            // This name is new in each run, so nothing had it at launch. If the run made
            // the folder that it is in, only a look at the launch can prove that one.
            let named = random.and_then(|random| by_chance(p, random));
            let named = named.filter(|part| {
                let above = |dir| anew.is_some_and(|anew| anew.contains(dir));
                !part.ancestors().skip(1).any(above) && !stood.claimed(&fold(rel))
            });
            let anew = beside.get(&claim.0).map(|(anew, _)| anew);
            let anew = anew.filter(|_| !matches!(kind, Kind::Missed { .. }));
            let stands = |top: &Path| matches!(root.inspect(top), Ok(Entry::Directory(_)));
            let top = match launch.there {
                Some(at) => stood.missing_there(&root, rel, at),
                None => stood
                    .missing(rel)
                    .or_else(|| named.map(Path::to_owned))
                    .or_else(|| {
                        let top = by_chance(p, anew.filter(|_| !stood.claimed(&fold(rel)))?)?;
                        stands(top).then(|| top.to_owned())
                    }),
            };
            // The verification covers only this name. A new parent must
            // still disappear. Neither a link nor a tracked file qualifies.
            let verified = matches!(
                kind,
                Kind::Rewritten {
                    verified: Some(_),
                    ..
                }
            ) && top.as_deref().is_none_or(|part| part == rel)
                && matches!(entry, Entry::Missing | Entry::File(_, false, _))
                && !stood.claimed(&fold(rel));
            if top.is_none() && !verified {
                continue;
            }
            // All that is left of it lies in that folder, so a later run finds none of it.
            let new = (random.zip(top.as_deref())).is_some_and(|(all, top)| all.contains(top));
            let made = !new
                && top
                    .as_deref()
                    .is_some_and(|top| anew.is_some_and(|anew| anew.contains(top)) && stands(top));
            if new || made || verified || matches!(kind, Kind::Below { .. } | Kind::Made { .. }) {
                input.extend_from_slice(b"./");
                input.extend_from_slice(p.as_bytes());
                input.push(0);
            }
            let may_stay = new || verified && matches!(entry, Entry::File(..));
            own.push((claim, top, verified, may_stay, made));
        }
        let mut absent = vec![];
        for (file, p) in asked {
            let rel = Path::new(p);
            // Anything can be asked for. An odd name must not cost the others.
            if validate(p.as_bytes()).is_ok()
                && matches!(root.inspect(rel), Ok(Entry::Missing))
                && let Some(lacks) = stood.missing(rel).and_then(|top| launch.lacks(&top))
            {
                input.extend_from_slice(b"./");
                input.extend_from_slice(p.as_bytes());
                input.push(0);
                absent.push((file, p, lacks));
            }
        }
        let raw = self.repo.tree()?.raw_ignored(&input)?;
        let ignored: HashSet<_> = git::records(&raw)?
            .filter_map(|name| name.strip_prefix(b"./"))
            .collect();
        let mut files = HashMap::<_, HashMap<_, _>>::new();
        for ((file, p, kind), top, verified, may_stay, made) in own {
            let missed = matches!(kind, Kind::Missed { .. });
            let mut lies_in = None;
            let (ask, again) = match kind {
                Kind::Rewritten { verified, .. } => {
                    lies_in = verified.filter(|dir| !dir.as_os_str().is_empty());
                    (false, None)
                }
                Kind::Below { again } | Kind::Made { again } => (true, again),
                Kind::Missed { again } => (false, again),
            };
            let ignored = ignored.contains(p.as_bytes());
            let verified = verified && ignored;
            if (!ask || ignored) && (top.is_some() || verified) {
                let top = top.unwrap_or_else(|| PathBuf::from(p));
                let input = again.filter(|part| part.starts_with(&top));
                let input = input.map(|part| match part.parent() {
                    // Nothing below it can be there without it (032-957).
                    _ if missed => top.clone(),
                    Some(folder) if part == Path::new(p) && part != top => folder.to_owned(),
                    _ => part,
                });
                let made = made && ignored;
                let input = input.or(lies_in.filter(|_| verified)).filter(|_| !made);
                let input = input.map(|part| part.to_string_lossy().into_owned());
                let asked = missed && other[&file].contains(&fold(&top));
                let own = Own {
                    top,
                    may_stay: may_stay && ignored,
                    input,
                    missed,
                    asked,
                    made,
                };
                let of = files.entry(file).or_default();
                of.insert(p.to_owned(), own);
            }
        }
        for (file, p, lacks) in absent {
            // Below an ignored directory a run often makes such names.
            if !ignored.contains(p.as_bytes()) {
                let of = unmoved.entry(file).or_default();
                of.absent.insert(p.to_owned(), lacks);
            }
        }
        let beside = beside.into_iter().map(|(file, (_, names))| (file, names));
        Ok(Scratch {
            files,
            unmoved,
            beside: beside.collect(),
            there: launch.there.is_some(),
            wrote,
        })
    }
}

mod launch;
pub(crate) use launch::Launch;
pub(super) use launch::Names;
use launch::Stood;
pub(crate) use launch::fold;
mod never;
mod unmoved;
use unmoved::unseen;
pub(crate) use unmoved::{Git, Stamp, Unmoved};

#[cfg(test)]
mod tests;
