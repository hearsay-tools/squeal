//! D6: one tier cut for a live run and a request left at startup.
use rusqlite::{Connection, OptionalExtension};
use squeal_keys::js::compare_utf16;
use squeal_store::{decode::inflate_raw, repos::TestFileRef};
use std::{
    collections::{HashMap, HashSet},
    io,
    path::Path,
    time::Instant,
};
pub fn reduce<'a>(
    db: &Connection,
    end: Instant,
    tier: usize,
    source: &str,
    names: &[&str],
    files: &mut Vec<usize>,
    entry: impl Fn(usize) -> io::Result<(&'a TestFileRef, &'a str)>,
) -> io::Result<()> {
    let own = |i: usize| entry(i).is_ok_and(|(file, _)| names.contains(&file.path.as_str()));
    let named = files.iter().copied().any(own);
    let mut ranked = vec![];
    let mut primary = vec![];
    for &i in files.iter() {
        if Instant::now() >= end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let (file, key) = entry(i)?;
        let direct = direct(db, file, key, source)?;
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
    primary.extend(ranked.into_iter().take(tier).map(|row| row.3));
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
pub fn namesakes<'a>(paths: impl Iterator<Item = &'a str>) -> impl Fn(&str) -> Vec<&'a str> {
    fn split(path: &str) -> Option<(&str, bool)> {
        let (stem, ext) = path.rsplit('/').next()?.rsplit_once('.')?;
        match ext {
            "py" => Some((stem, true)),
            "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" => Some((stem, false)),
            _ => None,
        }
    }
    let mut by_name = HashMap::<_, Vec<&str>>::new();
    for test in paths.collect::<HashSet<_>>() {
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
