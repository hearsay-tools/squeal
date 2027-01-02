//! Group only matching error, location and evidence. Count shared imports by block.
use super::{
    Entry, Origin, Outcome,
    lists::{Block, name, names, parts, paths},
};
use squeal_json::JsString;
use squeal_text::{
    js,
    js::to_fixed,
    words::{cap, list_paths, shell_word},
};
use std::collections::HashMap;

type Group<'a> = Vec<&'a Entry<'a>>;
const CHANGED: &str = "files changed here since this session started";
fn groups<'a>(entries: &'a [Entry<'a>], revision: i64) -> Vec<Group<'a>> {
    let mut keys = HashMap::new();
    let mut groups = Vec::<Group>::new();
    for e in entries
        .iter()
        .filter(|e| e.state.is_some_and(|s| s.seen.outcome == Outcome::Fail))
    {
        if let Some(summary) = e.summary() {
            let key = (e.seen(revision), summary, e.at(false), e.flaky());
            let i = *keys.entry(key).or_insert(groups.len());
            if i < groups.len() {
                groups[i].push(e);
                continue;
            }
        }
        groups.push(vec![e]);
    }
    groups
}

fn common<T: PartialEq>(group: &Group<'_>, get: impl Fn(&Entry<'_>) -> Option<T>) -> Option<T> {
    let first = get(group[0])?;
    group[1..]
        .iter()
        .all(|e| get(e).as_ref() == Some(&first))
        .then_some(first)
}

fn shared<'a>(groups: &[Group<'a>]) -> (Option<&'a [JsString]>, Option<JsString>) {
    let mut by_paths = HashMap::new();
    for (i, group) in groups.iter().enumerate() {
        if let Some(p) = group[0].facts.touched.as_deref()
            && group.iter().all(|e| e.facts.touched.as_deref() == Some(p))
        {
            by_paths.entry(p).or_insert((0, i)).0 += 1;
        }
    }
    let Some((paths, _)) = by_paths
        .into_iter()
        .filter(|(_, (n, _))| *n >= 2)
        .max_by_key(|(_, (n, i))| (*n, std::cmp::Reverse(*i)))
    else {
        return (None, None);
    };
    let all = groups.iter().map(Vec::len).sum::<usize>();
    let n = groups
        .iter()
        .flatten()
        .filter(|e| e.facts.touched.as_deref() == Some(paths))
        .count();
    let tests = if n == all {
        format!("the {n} failing tests")
    } else {
        format!("{n} of the {all} failing tests")
    };
    let line = if paths.is_empty() {
        format!("None of the {CHANGED} are imported by {tests}").into()
    } else {
        let who = if n == all {
            format!("All {n} failing tests")
        } else {
            tests
        };
        js![who, " import ", CHANGED, ": ", list_paths(paths, 3.)]
    };
    (Some(paths), Some(cap(&line, 1000.)))
}

fn loads(g: &Group<'_>) -> Option<JsString> {
    let mut loads = g.iter().filter_map(|e| e.facts.load);
    let first = loads.next()?;
    if g.len() == 1 {
        return Some(format!("load average {} when it ran", to_fixed(first, 2)).into());
    }
    let (a, b) = loads.fold((first, first), |(a, b), x| (a.min(x), b.max(x)));
    let (low, high) = (to_fixed(a, 2), to_fixed(b, 2));
    let range = if low == high {
        low
    } else {
        format!("{low} to {high}")
    };
    Some(format!("load average {range} when they ran").into())
}

fn common_dir(files: &[&JsString]) -> JsString {
    let mut prefix: Vec<_> = files[0].units().collect();
    for file in &files[1..] {
        let n = prefix
            .iter()
            .copied()
            .zip(file.units())
            .take_while(|(a, b)| a == b)
            .count();
        prefix.truncate(n);
    }
    prefix.truncate(prefix.iter().rposition(|&u| u == b'/' as u16).unwrap_or(0));
    JsString::from_utf16(prefix)
}

fn command(g: &Group<'_>, cli: &JsString) -> JsString {
    let first = g[0];
    let files = paths(&g.iter().map(|e| e.check).collect::<Vec<_>>());
    let mut words = vec![js!["Full list: ", cli, " failures"]];
    if !files.iter().any(|f| f.is_empty()) {
        if files.len() <= 3 {
            words.extend(files.iter().map(|f| shell_word(f)));
        } else {
            let dir = common_dir(&files);
            if !dir.is_empty() {
                words.push(shell_word(&dir));
            }
        }
    }
    // Array.from counts code points, unlike the UTF-16 message and summary caps.
    let summary = first.summary().unwrap();
    let n: usize = summary
        .code_points()
        .take_while(|p| *p != Ok('\n'))
        .take(120)
        .map(|p| p.map_or(1, char::len_utf16))
        .sum();
    if n > 0 {
        words.push(js!["--error ", shell_word(&summary.slice(0, n))]);
    }
    words.push("--per-check --limit all".into());
    if matches!(
        first.state.unwrap().evidence.origin,
        Origin::Inherited { .. }
    ) {
        words.push("--all-worktrees".into());
    }
    js::join(&words, " ")
}

pub(super) fn failures<'a>(
    entries: &'a [Entry<'a>],
    revision: i64,
    cli: &JsString,
    pointed: &mut bool,
) -> (Vec<Block<'a>>, Vec<JsString>) {
    let groups = groups(entries, revision);
    let (covered, line) = shared(&groups);
    let mut tail: Vec<_> = line.into_iter().collect();
    if let Some(g) = groups.first() {
        tail.push(js![
            "Full output: ",
            cli,
            " why ",
            shell_word(&name(g[0].check))
        ]);
    }
    let blocks = groups
        .iter()
        .map(|g| {
            let first = g[0];
            let checks: Vec<_> = g.iter().map(|e| e.check).collect();
            let mut lines = vec![first.seen(revision)];
            lines.extend(first.summary().map(|s| cap(s, 300.)));
            lines.extend(common(g, |e| e.at(true)).or_else(|| first.at(false)));
            lines.extend(common(g, |e| {
                let p = e.facts.touched.as_deref()?;
                if Some(p) == covered {
                    return None;
                }
                Some(if p.is_empty() {
                    format!("none of the {CHANGED} are in its imports").into()
                } else {
                    js!["its imports include ", CHANGED, ": ", list_paths(p, 3.)]
                })
            }));
            lines.extend(loads(g));
            if first.state.is_some_and(|s| s.evidence.waits_for_edit) {
                lines.push(js![
                    "the next edit or `",
                    cli,
                    " run --all --wait` starts it again; its tests wait until then"
                ]);
            }
            first.notes(&mut lines, pointed);
            let head = if g.len() == 1 {
                js!["FAIL  ", name(first.check)]
            } else {
                lines.extend(names(&checks, true));
                lines.push(command(g, cli));
                format!(
                    "FAIL  {} checks with one error and location ({})",
                    checks.len(),
                    parts(&checks, true)
                )
                .into()
            };
            Block::new("FAIL", checks, head, lines)
        })
        .collect();
    (blocks, tail)
}
