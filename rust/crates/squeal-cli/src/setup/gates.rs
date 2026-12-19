//! Only explicit execution instructions in tracked instruction files are editable. A gate
//! defaults to keep. Prose, negations, fenced code and commands in skills are mentions.
use super::*;
use squeal_json::object;
use std::collections::{BTreeMap, HashSet};
fn outside(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut inside = false;
    text.split('\n').enumerate().filter(move |(_, l)| {
        if re!(r"^<!-- squeal:begin v[0-9]+").is_match(l) {
            inside = true;
        }
        if !inside {
            return true;
        }
        if l.starts_with("<!-- squeal:end -->") {
            inside = false;
        }
        false
    })
}
fn mention(file: &str, i: usize, line: &str) -> Value {
    object! {"file"=>file,"line"=>(i+1) as i64,"text"=>line}
}
fn squeal(line: &str) -> bool {
    re!(r"(?i)\bsqueal\b").is_match(line)
}
pub(super) fn named(root: &Path, files: &[Value]) -> Vec<Value> {
    files
        .iter()
        .filter_map(|f| {
            let path = s(&f["path"]);
            let text = fs::read_to_string(root.join(path)).ok()?;
            let (i, l) = outside(&text).find(|(_, l)| squeal(l))?;
            Some(mention(path, i, l))
        })
        .collect()
}
fn commands(line: &str, node: bool) -> impl Iterator<Item = regex::Match<'_>> {
    let pattern = if node {
        re!(r"npx vitest(?: run)?|vitest run|npm(?: run)? test|node (?:[^\s`]+ )*--test")
    } else {
        re!(r"npx vitest(?: run)?|vitest run|npm(?: run)? test")
    };
    pattern.find_iter(line).filter(|m| {
        let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
        if line[..m.start()].ends_with(word) {
            return false;
        }
        let tail = &line[m.end()..];
        if m.as_str().starts_with("npm") {
            !tail.starts_with(word) && !tail.starts_with(':')
        } else {
            !m.as_str().starts_with("node") || !tail.starts_with(word)
        }
    })
}
fn prose(line: &str) -> String {
    re!(r"`[^`]*`")
        .replace_all(line, |m: &regex::Captures<'_>| "x".repeat(m[0].len()))
        .into_owned()
}
fn stops(line: &str) -> Vec<usize> {
    let p = prose(line);
    let p = re!(r#""[^"]*(?:"|$)|“[^”]*(?:”|$)"#)
        .replace_all(&p, |m: &regex::Captures<'_>| "x".repeat(m[0].len()));
    let mut depth = 0usize;
    let mut ends = vec![];
    for (i, c) in p.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '.' | '!' | '?'
                if depth == 0
                    && !re!(r"(?i)(?:^|[^\w.])(?:e\.g|i\.e|etc|vs|cf)$").is_match(&p[..i]) =>
            {
                let tail = p[i + 1..].trim_start_matches([')', ']', '*', '_', '"', '\'', '”', '’']);
                if tail.is_empty() || tail.starts_with(char::is_whitespace) {
                    ends.push(p.len() - tail.len());
                }
            }
            _ => {}
        }
    }
    ends
}
fn ends(line: &str) -> bool {
    stops(line).last() == Some(&line.trim_end().len())
}
fn sentence_end(line: &str, at: usize) -> Option<usize> {
    stops(line)
        .into_iter()
        .find(|&i| i > at && i < line.trim_end().len())
}
fn block_start(line: &str) -> bool {
    re!(r"^\s*(?:[-*+]\s|\d+[.)]\s|#|>|\||```|~~~|<!--)").is_match(line)
}
fn instructs(line: &str, at: usize, prev: &str, compound: bool) -> bool {
    let p = prose(line);
    if squeal(line)
        || re!(r#""[^"]*(?:"|$)|“[^”]*(?:”|$)"#)
            .find_iter(&p)
            .any(|m| m.range().contains(&at))
    {
        return false;
    }
    let start = stops(line)
        .into_iter()
        .take_while(|&i| i <= at)
        .last()
        .unwrap_or_default();
    if start == 0
        && !prev.trim().is_empty()
        && !block_start(line)
        && !re!(r"^\s*(?:#|\||```|~~~|<!--)|-->\s*$").is_match(prev)
        && !ends(prev)
    {
        return false;
    }
    let prefix = line[start..at].trim_start();
    // Rust regex has no lookahead. Accept the direct Verification: form only
    // before a code span; otherwise it can still label a normal imperative.
    let direct = re!(r"(?i)^(?:[-*+]\s+|\d+[.)]\s+)?[*_]*verification:[*_]*\s+")
        .find(prefix)
        .filter(|m| line[start..].trim_start()[m.end()..].starts_with('`'));
    let Some(verb) = direct.or_else(|| {
        re!(r"(?i)^(?:[-*+]\s+|\d+[.)]\s+)?[*_]*(?:[a-z]\w*(?: \w+)?:[*_]*\s+)?(?:(?:always|also|then),?\s+)?(?:run|use|execute|verify with|before you finish,\s+run)\s").find(prefix)
    }) else {
        return false;
    };
    let rest = &prefix[verb.end()..];
    !re!(r"(?i)^\s*of\b").is_match(rest)
        && !re!(
            r"(?i)\b(?:do not|don['’]t|never|not|instead of|rather than|avoid|without|except)\b"
        )
        .is_match(prefix)
        && !re!(r"(?i)\bas\s+an?\s+example\b")
            .is_match(&p[at..sentence_end(line, at).unwrap_or(line.len())])
        && (compound
            || re!(r"(?i)^(?:(?:exactly|one|full|and|then)\s+|`[^`]+`[\s,]*)*$").is_match(rest))
}
fn reword(line: &str, at: usize, cmd: &str) -> String {
    let mut replaced = line.to_owned();
    let checkpoint = "squeal run --all --wait 110000";
    replaced.replace_range(at..at + cmd.len(), checkpoint);
    let fallback = format!(
        "If it exits 3 at its deadline, run it again; if it exits 3 for another reason, `squeal` is unavailable, or you doubt its result, run `{cmd}` instead."
    );
    if let Some(end) = sentence_end(&replaced, at) {
        replaced.insert_str(end, &format!(" {fallback}"));
        return replaced;
    }
    format!(
        "{}{} {fallback}",
        replaced.trim_end(),
        if ends(&replaced) { "" } else { "." }
    )
}
fn gate(lines: &[&str], i: usize, file: &str, node: bool) -> Option<Value> {
    let line = lines[i];
    let spans = re!(r"`([^`]+)`")
        .captures_iter(line)
        .filter_map(|c| c.get(1))
        .filter(|m| commands(m.as_str(), node).next().is_some())
        .collect::<Vec<_>>();
    let (cmd, start, at) = if let Some(m) = spans.first() {
        (m.as_str(), m.start(), m.start() - 1)
    } else {
        let m = commands(line, node).next()?;
        (m.as_str(), m.start(), m.start())
    };
    let shell = if spans.is_empty() { line.trim() } else { cmd };
    let mut runs = commands(shell, node);
    let first = runs.next()?;
    let compound = if spans.len() > 1 || runs.next().is_some() {
        Some("runs the test command more than once".to_owned())
    } else if re!(r"[;|&<>]|\$\(").is_match(shell)
        || re!(r"(?:^|\s)(?:[A-Za-z_]\w*=|(?:cross-)?env\s)").is_match(&shell[..first.start()])
    {
        Some(format!("runs more than the test command: `{shell}`"))
    } else {
        None
    };
    if !instructs(
        line,
        at,
        if i == 0 { "" } else { lines[i - 1] },
        compound.is_some(),
    ) {
        return None;
    }
    let continued = lines
        .get(i + 1)
        .is_some_and(|l| !l.trim().is_empty() && !block_start(l));
    let reason = if !ends(line)
        && sentence_end(line, at).is_none()
        && (continued || line.trim_end().ends_with([',', ';', ':', '-', '–', '—']))
    {
        Some("its sentence goes on past the line".into())
    } else {
        compound
    };
    let proposed = reason.is_none().then(|| reword(line, start, cmd));
    Some(
        object! {"id"=>format!("{file}:{}",i+1),"file"=>file,"line"=>(i+1) as i64,"text"=>line,"command"=>cmd,"proposed"=>proposed,"reason"=>reason},
    )
}
pub(super) fn scan(root: &Path, tracked: &[String], node: bool) -> (Vec<Value>, Vec<Value>) {
    let (mut gates, mut mentions, mut seen) = (vec![], vec![], HashSet::new());
    for path in tracked {
        let instruction = block::instruction(path);
        if !instruction && !re!(r"^\.(claude|agents|codex)/.*\.md$").is_match(path) {
            continue;
        }
        let real = block::resolve(root, path);
        if !seen.insert(real.clone()) {
            continue;
        }
        let file = block::name(root, &real, path);
        let Ok(text) = fs::read_to_string(&real) else {
            continue;
        };
        let lines = text.split('\n').collect::<Vec<_>>();
        let mut fenced = false;
        for (i, l) in outside(&text) {
            if re!(r"^\s*(```|~~~)").is_match(l) {
                fenced = !fenced;
                continue;
            }
            if l.contains("squeal run --all") || commands(l, node).next().is_none() {
                continue;
            }
            if instruction
                && !fenced
                && let Some(g) = gate(&lines, i, file, node)
            {
                gates.push(g);
            } else {
                mentions.push(mention(file, i, l));
            }
        }
    }
    (gates, mentions)
}
pub(super) fn selected<'a>(
    gates: &'a Value,
    choices: &[(String, bool)],
) -> Result<Vec<&'a Value>, String> {
    let mut chosen = vec![];
    for (id, edit) in choices {
        let g = list(gates)
            .iter()
            .find(|g| g["id"] == id.as_str())
            .ok_or_else(|| format!("no gate line {id}; squeal setup --plan lists them"))?;
        if !*edit {
            continue;
        }
        if g["proposed"].is_null() {
            return Err(format!("{id}: {}; reword it by hand", s(&g["reason"])));
        }
        chosen.push(g);
    }
    Ok(chosen)
}
pub(super) fn apply(root: &Path, chosen: &[&Value]) -> Result<(), String> {
    let mut files = BTreeMap::new();
    for gate in chosen {
        let path = block::checked(root, s(&gate["file"]))?;
        files.entry(path).or_insert_with(Vec::new).push(gate);
    }
    for (path, gates) in files {
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut lines = text.split('\n').collect::<Vec<_>>();
        for g in gates {
            let n = g["line"].as_i64().unwrap() as usize - 1;
            if lines.get(n) != Some(&s(&g["text"])) && lines.get(n) != Some(&s(&g["proposed"])) {
                return Err(format!("gate line {} has changed", s(&g["id"])));
            }
            lines[n] = s(&g["proposed"]);
        }
        write_file(&path, &lines.join("\n"))?;
    }
    Ok(())
}
