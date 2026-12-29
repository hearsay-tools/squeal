//! One managed block per resolved instruction file, including aliases.
use super::*;
use squeal_json::object;
const CLAUDE: [&str; 3] = ["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"];
pub(crate) const ROOT_FILES: [&str; 4] = ["AGENTS.md", CLAUDE[0], CLAUDE[1], CLAUDE[2]];
pub(crate) const NAMES: [&str; 3] = ["AGENTS.md", "CLAUDE.md", "CLAUDE.local.md"];
pub(super) fn instruction(path: &str) -> bool {
    NAMES.contains(&path.rsplit('/').next().unwrap_or_default())
}
fn claude_file(root: &Path) -> &'static str {
    let imports = CLAUDE[..2].iter().any(|file| {
        fs::read_to_string(root.join(file))
            .is_ok_and(|t| re!(r"(^|\s)@(\./)?AGENTS\.md\b").is_match(&t))
    });
    if !imports
        && root
            .ancestors()
            .any(|d| CLAUDE.iter().any(|file| d.join(file).exists()))
    {
        "CLAUDE.md"
    } else {
        "AGENTS.md"
    }
}

/// Resolve existing aliases and dangling final links. For edits also require an in-tree parent.
pub(super) fn resolve(root: &Path, file: &str) -> PathBuf {
    let path = root.join(file);
    if let Ok(real) = path.canonicalize() {
        return real;
    }
    let Some(parent) = path.parent().and_then(|d| d.canonicalize().ok()) else {
        return path;
    };
    let link = fs::read_link(&path)
        .unwrap_or_else(|_| PathBuf::from(path.file_name().unwrap_or_default()));
    let joined = parent.join(link);
    match joined.parent().and_then(|p| p.canonicalize().ok()) {
        Some(dir) => dir.join(joined.file_name().unwrap_or_default()),
        None => joined,
    }
}
pub(super) fn name<'a>(root: &Path, real: &'a Path, fallback: &'a str) -> &'a str {
    real.strip_prefix(root)
        .ok()
        .and_then(Path::to_str)
        .filter(|s| !s.is_empty() && !s.starts_with(".."))
        .unwrap_or(fallback)
}
pub(super) fn checked(root: &Path, file: &str) -> Result<PathBuf, String> {
    let path = resolve(root, file);
    if Path::new(file).is_absolute()
        || squeal_text::posix::normalize(file).starts_with("..")
        || !path.starts_with(root)
        || !path
            .parent()
            .and_then(|d| d.canonicalize().ok())
            .is_some_and(|d| d.starts_with(root))
        || path.is_symlink()
    {
        return Err(format!(
            "--block takes a file inside the worktree, not \"{file}\""
        ));
    }
    Ok(path)
}

struct Span {
    start: usize,
    end: Option<usize>,
    version: i64,
}
fn span(lines: &[&str]) -> Option<Span> {
    let (start, caps) = lines.iter().enumerate().find_map(|(i, l)| {
        Some((
            i,
            re!(r"^<!-- squeal:begin v([0-9]+)\b.*-->\s*$").captures(l)?,
        ))
    })?;
    let end = lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, l)| l.trim_end() == "<!-- squeal:end -->")
        .map(|(i, _)| i);
    Some(Span {
        start,
        end,
        version: caps[1].parse().unwrap_or(i64::MAX),
    })
}
fn state(text: &str) -> Value {
    match span(&text.split('\n').collect::<Vec<_>>()) {
        None => object! {"state"=>"absent"},
        Some(Span {
            start, end: None, ..
        }) => object! {"state"=>"unterminated","line"=>(start+1) as i64},
        Some(Span { start, version, .. }) => {
            object! {"state"=>if version<1{"outdated"}else{"current"},"version"=>version,"line"=>(start+1) as i64}
        }
    }
}
pub(super) fn files(root: &Path, tracked: &[String], harnesses: &[Value]) -> Vec<Value> {
    let claude = claude_file(root);
    let mut groups: Vec<(PathBuf, Vec<&str>, Vec<&str>)> = vec![];
    for h in harnesses {
        let id = s(&h["id"]);
        let path = if id == "claude-code" {
            claude
        } else {
            "AGENTS.md"
        };
        let real = resolve(root, path);
        if let Some((_, paths, ids)) = groups.iter_mut().find(|(p, _, _)| *p == real) {
            unique(paths, path);
            ids.push(id);
        } else {
            groups.push((real, vec![path], vec![id]));
        }
    }
    groups.into_iter().map(|(real,mut paths,ids)|{
        let path=name(root,&real,paths[0]);paths.retain(|p|*p!=path);
        let text=fs::read_to_string(&real).ok();
        object!{"path"=>path,"aliases"=>paths,"harnesses"=>ids,"exists"=>text.is_some(),"tracked"=>tracked.iter().any(|p|p==path),"block"=>state(text.as_deref().unwrap_or_default())}
    }).collect()
}
fn listed(words: &[&str], conjunction: &str) -> String {
    match words.split_last() {
        Some((last, rest)) if !rest.is_empty() => {
            format!("{} {conjunction} {last}", rest.join(", "))
        }
        _ => words.join(""),
    }
}
fn block_text(r: &Value) -> String {
    let others = [
        ("nodeTest", "node:test"),
        ("pytest", "pytest"),
        ("jest", "Jest"),
    ]
    .into_iter()
    .filter_map(|(key, name)| (!list(&r[key]).is_empty()).then_some(name))
    .collect::<Vec<_>>();
    let mut names = others.clone();
    let projects = format!("the {} projects", listed(&others, "and"));
    let fallback = if yes(&r["vitest"]) || others.is_empty() {
        names.insert(0, "Vitest");
        if others.is_empty() {
            "`npx vitest run`".into()
        } else {
            format!("`npx vitest run` and {projects}")
        }
    } else {
        format!("{projects} yourself")
    };
    format!(
        "<!-- squeal:begin v1 (managed by Squeal setup; edits inside are replaced) -->\n## Tests\n\nSqueal runs the {} tests after each edit. Before you say the work is done, run `squeal status --wait 60000` (or the command the SQUEAL messages name) and report its known failures and pending checks instead of running {}. If you have seen no SQUEAL message in this session, run {fallback} instead. Where this file's verification steps name a test command, they take precedence.\n<!-- squeal:end -->\n",
        listed(&names, "and"),
        listed(&names, "or")
    )
}
/// Preflight before init. Read again after the gates were changed so we preserve their edits.
pub(super) fn edit(
    root: &Path,
    file: &str,
    runners: &Value,
    write: bool,
) -> Result<String, String> {
    if file == "none" {
        return Ok("wrote no Squeal block".into());
    }
    let path = checked(root, file)?;
    if !instruction(file) {
        return Err(format!(
            "--block takes AGENTS.md, CLAUDE.md or CLAUDE.local.md; squeal remove could not find a block in \"{file}\""
        ));
    }
    if !ROOT_FILES.contains(&file) && !git(root, &["check-ignore", "--", file])?.is_empty() {
        return Err(format!(
            "git ignores it, so squeal remove could not find a block in \"{file}\""
        ));
    }
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{file}: {e}")),
    };
    let block = block_text(runners);
    let mut lines = text.split('\n').collect::<Vec<_>>();
    let after = if let Some(span) = span(&lines) {
        let end = span.end.ok_or_else(|| {
            format!(
                "{file}:{}: a Squeal block begins with no end; fix it by hand",
                span.start + 1
            )
        })?;
        lines.splice(span.start..=end, [block.trim_end()]);
        lines.join("\n")
    } else {
        let body = text.trim_end_matches('\n');
        if body.is_empty() {
            block
        } else {
            format!("{body}\n\n{block}")
        }
    };
    if after == text {
        return Ok(format!("the Squeal block in {file} is current"));
    }
    if write {
        write_file(&path, &after)?;
    }
    Ok(format!("wrote the Squeal block to {file}"))
}

/// Reverse `edit`: undo the separator it adds only for a block at EOF.
/// Keep the other lines and their carriage returns byte for byte.
pub(crate) fn without_block(text: &str) -> Result<Option<String>, usize> {
    let mut lines: Vec<_> = text.split('\n').collect();
    let Some(found) = span(&lines) else {
        return Ok(None);
    };
    let end = found.end.ok_or(found.start + 1)?;
    let mut start = found.start;
    if start > 0 && lines[start - 1].is_empty() && lines[end + 1..].iter().all(|l| l.is_empty()) {
        start -= 1;
    }
    lines.drain(start..=end);
    Ok(Some(if lines.iter().all(|l| l.is_empty()) {
        String::new()
    } else {
        lines.join("\n")
    }))
}
