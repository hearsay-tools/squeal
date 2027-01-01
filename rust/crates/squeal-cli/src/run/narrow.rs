//! Narrow each source independently, within each group. The live checkpoint
//! supplies reachability; the v1 import walk at that exact key distinguishes
//! direct importers from transitive readers. Never hold a read across IPC.
use super::*;
use rusqlite::{Connection, OpenFlags};
use squeal_daemon::narrow::namesakes;
use squeal_daemon::scratch::Scratch;
use squeal_store::StoreKind;
use std::collections::{HashMap, HashSet};

pub(super) type Entry<'a> = (TestFileRef, String, &'a Value);
#[derive(Default)]
pub(super) struct Cut {
    pub selected: HashSet<usize>,
    /// The group's files the paths reach, before the tier cut. Durations move
    /// the cut, never this set.
    pub reached: HashSet<usize>,
    pub omitted: usize,
    pub unmatched: Vec<String>,
    pub not_run: Vec<String>,
    pub others: Vec<Value>,
    /// A path is not a listed test file, so what it selects can lack the files
    /// of a runner that cannot list (032-1416).
    pub open: bool,
}

impl Cut {
    pub fn new(
        plan: &Plan,
        live: &Live,
        revision: i64,
        inventory: &[Entry<'_>],
    ) -> io::Result<Self> {
        let mut cut = Self::default();
        let mut seen = HashSet::new();
        let mut others: Vec<(String, HashSet<usize>, Vec<String>)> = vec![];
        let names = namesakes(inventory.iter().map(|row| row.0.path.as_str()));
        let test_names = std::cell::LazyCell::new(|| {
            crate::test_names::TestNames::new(&plan.root, &plan.settings)
        });
        for path in &plan.args.paths {
            if !seen.insert(path) {
                continue;
            }
            let own = inventory.iter().any(|(f, _, _)| f.path == *path);
            cut.open |= !own;
            let mut hits = HashMap::<&str, Vec<usize>>::new();
            if own {
                for (i, (f, g, _)) in inventory.iter().enumerate() {
                    if f.path == *path {
                        hits.entry(g).or_default().push(i);
                    }
                }
            } else {
                let reply = live.checkpoint(Some(path), false)?;
                if reply["revision"] != revision {
                    return Err(io::Error::new(
                        io::ErrorKind::WouldBlock,
                        "revision changed during selection",
                    ));
                }
                let tests = reply["tests"]
                    .as_array()
                    .ok_or(io::ErrorKind::InvalidData)?;
                if reply["total"] != tests.len() as i64 {
                    return Err(io::Error::new(
                        io::ErrorKind::WouldBlock,
                        "the test inventory is not ready",
                    ));
                }
                let paths: HashSet<_> = tests.iter().filter_map(Value::as_str).collect();
                for (i, (f, g, _)) in inventory.iter().enumerate() {
                    if paths.contains(f.path.as_str()) {
                        hits.entry(g).or_default().push(i);
                    }
                }
                if hits.values().map(Vec::len).sum::<usize>() != tests.len() {
                    return Err(io::Error::other(
                        "ambiguous project selection at this revision",
                    ));
                }
            }
            // Only explicit path waits ask for a verdict of the named files.
            // --base requests coverage of a diff, not of every changed path.
            if !own
                && plan.args.base.is_none()
                && plan.args.wait.is_some()
                && plan.root.join(path).is_file()
                && test_names.test(path)
            {
                cut.not_run.push(path.clone());
            } else if hits.is_empty() {
                cut.unmatched.push(path.clone());
            }
            let marked = names(path);
            for group in plan.policy.groups() {
                let Some(group) = group.name.as_str() else {
                    continue;
                };
                let Some(mut files) = hits.remove(group) else {
                    continue;
                };
                if group == plan.args.name {
                    cut.reached.extend(files.iter().copied());
                }
                if !own && files.len() > plan.tier {
                    reduce(plan, live, inventory, path, &marked, &mut files)?;
                }
                if group == plan.args.name {
                    cut.selected.extend(files);
                    continue;
                }
                let i = others
                    .iter()
                    .position(|(g, _, _)| g == group)
                    .unwrap_or_else(|| {
                        others.push((group.into(), HashSet::new(), vec![]));
                        others.len() - 1
                    });
                others[i].1.extend(files);
                others[i].2.push(path.clone());
            }
        }
        cut.omitted = cut.reached.difference(&cut.selected).count();
        cut.others = others
            .into_iter()
            .map(|(group, files, paths)| {
                object! {"group"=>group,"files"=>files.len() as i64,"paths"=>paths}
            })
            .collect();
        Ok(cut)
    }
}

fn reduce(
    plan: &Plan,
    live: &Live,
    inventory: &[Entry<'_>],
    source: &str,
    names: &[&str],
    files: &mut Vec<usize>,
) -> io::Result<()> {
    let path = Scratch::open_live(&plan.root)?.database(StoreKind::Main)?;
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .map_err(io::Error::other)?;
    db.busy_timeout(
        live.end
            .saturating_duration_since(Instant::now())
            .min(Duration::from_secs(2)),
    )
    .map_err(io::Error::other)?;
    squeal_daemon::narrow::reduce(&db, live.end, plan.tier, source, names, files, |i| {
        let (file, _, row) = &inventory[i];
        Ok((file, row["key"].as_str().ok_or(io::ErrorKind::InvalidData)?))
    })
}
