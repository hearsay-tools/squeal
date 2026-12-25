//! Narrow each source independently, within each group. The live checkpoint
//! supplies reachability; the v1 import walk at that exact key distinguishes
//! direct importers from transitive readers. Never hold a read across IPC.
use super::*;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use squeal_daemon::scratch::Scratch;
use squeal_keys::js::compare_utf16;
use squeal_store::{StoreKind, decode::inflate_raw};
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
    pub others: Vec<Value>,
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
        let names = namesakes(inventory);
        for path in &plan.args.paths {
            if !seen.insert(path) {
                continue;
            }
            let own = inventory.iter().any(|(f, _, _)| f.path == *path);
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
            if hits.is_empty() {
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
    let own = |i: usize| names.contains(&inventory[i].0.path.as_str());
    let named = files.iter().copied().any(own);
    let mut ranked = vec![];
    let mut primary = vec![];
    for &i in files.iter() {
        if Instant::now() >= live.end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let (file, _, row) = &inventory[i];
        let key = row["key"].as_str().ok_or(io::ErrorKind::InvalidData)?;
        let direct = direct(&db, file, key, source)?;
        let keep = if named { own(i) } else { direct };
        if keep {
            primary.push(i);
            continue;
        }
        let duration: Option<f64> = db.query_row(
            "SELECT max(max(CASE WHEN c.kind='file' THEN r.duration_ms ELSE 0 END),
              sum(CASE WHEN c.kind='file' THEN 0 ELSE r.duration_ms END))
            FROM results r JOIN checks c ON c.id=r.check_id
            WHERE c.project=?1 AND c.test_path=?2 AND r.key=(
              SELECT r2.key FROM results r2 JOIN checks c2 ON c2.id=r2.check_id
              WHERE c2.project=?1 AND c2.test_path=?2 ORDER BY r2.recorded_at DESC,r2.rowid DESC LIMIT 1)",
            (&file.project, &file.path), |r| r.get(0),
        ).map_err(io::Error::other)?;
        ranked.push((!direct, duration.unwrap_or(f64::INFINITY), file, i));
    }
    ranked.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.total_cmp(&b.1))
            .then_with(|| compare_utf16(&a.2.project, &b.2.project))
            .then_with(|| compare_utf16(&a.2.path, &b.2.path))
    });
    primary.extend(ranked.into_iter().take(plan.tier).map(|row| row.3));
    *files = primary;
    Ok(())
}
fn direct(db: &Connection, file: &TestFileRef, key: &str, source: &str) -> io::Result<bool> {
    let bytes: Option<Vec<u8>> = db
        .query_row(
            "SELECT imports FROM test_file_imports WHERE project=? AND path=? AND key=?",
            (&file.project, &file.path, key),
            |r| r.get(0),
        )
        .optional()
        .map_err(io::Error::other)?;
    let Some(bytes) = bytes else { return Ok(false) };
    let raw = inflate_raw(&bytes).map_err(io::Error::other)?;
    let graph = squeal_json::parse(&String::from_utf8_lossy(&raw)).map_err(io::Error::other)?;
    Ok(graph
        .as_array()
        .ok_or(io::ErrorKind::InvalidData)?
        .iter()
        .any(|r| {
            r[0] == file.path.as_str()
                && [1, 2].into_iter().any(|i| {
                    r[i].as_array()
                        .is_some_and(|targets| targets.iter().any(|p| p.as_str() == Some(source)))
                })
        }))
}
// As in namesakes.ts, prefer siblings, __tests__ and mirrored src trees.
// Only a unique name can match outside those directories.
fn namesakes<'a>(inventory: &'a [Entry<'_>]) -> impl Fn(&str) -> Vec<&'a str> {
    fn split(path: &str) -> Option<(&str, bool)> {
        let (stem, ext) = path.rsplit('/').next()?.rsplit_once('.')?;
        match ext {
            "py" => Some((stem, true)),
            "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" => Some((stem, false)),
            _ => None,
        }
    }
    let mut by_name = HashMap::<_, Vec<&str>>::new();
    for test in inventory
        .iter()
        .map(|e| e.0.path.as_str())
        .collect::<HashSet<_>>()
    {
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
