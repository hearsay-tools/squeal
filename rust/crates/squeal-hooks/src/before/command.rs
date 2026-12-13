//! `test-command.ts` and `runners/*/describe.ts`. Never expand, evaluate or execute shell input.

use super::files::absolute;

type Scripts<'a> = &'a [(&'a str, &'a str)];

/// Canonical worktree and real tool cwd. Include every candidate project, not just the first.
pub struct Context<'a> {
    pub root: &'a str,
    pub cwd: &'a str,
    pub scripts: Scripts<'a>,
    pub node: &'a [NodeProject<'a>],
    pub pytest: &'a [Python<'a>],
    pub jest: &'a [Jest<'a>],
}

pub struct NodeProject<'a> {
    pub name: &'a str,
    pub cwd: Option<&'a str>,
    pub node: Option<&'a str>,
    pub argv: &'a [&'a str],
    pub include: &'a [&'a str],
    pub has_env: bool,
}

pub struct Project<'a> {
    pub name: &'a str,
    /// Absolute configured directory (used to resolve arguments), then its real path.
    pub dir: &'a str,
    pub real_dir: &'a str,
    pub args: &'a [&'a str],
    pub has_env: bool,
}

pub struct Python<'a> {
    pub project: Project<'a>,
    pub environment: Option<&'a str>,
}

pub struct Jest<'a> {
    pub project: Project<'a>,
    /// Non-inline and plain Jest discovers exactly this configuration from this directory.
    pub discoverable: bool,
    pub filtered: bool,
    pub scripts: Scripts<'a>,
}

/// Empty vectors represent the unrestricted form, *not* proof it can be resolved.
#[derive(PartialEq, Eq)]
pub enum Command {
    Vitest(Vec<String>),
    Node {
        project: String,
        files: Vec<String>,
    },
    Pytest {
        project: String,
        paths: Vec<String>,
    },
    Jest {
        project: String,
        dir: String,
        paths: Vec<String>,
    },
}

fn split(text: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' => {
                if let Some(w) = word.take() {
                    words.push(w)
                }
            }
            '\'' | '"' => {
                let part = word.get_or_insert_with(String::new);
                loop {
                    let q = chars.next()?;
                    if q == c {
                        break;
                    }
                    if c == '"' && "$`\\".contains(q) {
                        return None;
                    }
                    part.push(q);
                }
            }
            c if "|&;()<>$`\\#*?[]{}~!\n\r".contains(c) => return None,
            c => word.get_or_insert_with(String::new).push(c),
        }
    }
    words.extend(word);
    if let Some((name, _)) = words.first()?.split_once('=')
        && !name.is_empty()
        && !name.as_bytes()[0].is_ascii_digit()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return None;
    }
    Some(words)
}

fn script(name: &str, scripts: Scripts<'_>) -> Option<Vec<String>> {
    let pre = format!("pre{name}");
    let post = format!("post{name}");
    if scripts.iter().any(|(s, _)| *s == pre || *s == post) {
        return None;
    }
    split(scripts.iter().find(|(s, _)| *s == name)?.1)
}

fn line_filter(word: &str) -> bool {
    fn digits(s: &str) -> bool {
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
    }
    word.rsplit_once(':').is_some_and(|(_, n)| {
        digits(n)
            || n.split_once('-')
                .is_some_and(|(a, b)| digits(a) && digits(b))
    })
}

fn vitest(words: &[&str]) -> Option<Command> {
    let words = words.strip_prefix(&["npx"]).unwrap_or(words);
    let mut rest = words
        .strip_prefix(&["vitest", "run"])?
        .iter()
        .copied()
        .peekable();
    let mut filters = Vec::new();
    let silent = |value: &str| matches!(value, "true" | "false" | "yes" | "no" | "passed-only");
    while let Some(word) = rest.next() {
        match word {
            "--silent" => {
                if let Some(value) = rest.next_if(|s| !s.starts_with('-'))
                    && !silent(value)
                {
                    return None;
                }
            }
            "--reporter" => {
                if rest.next()?.starts_with('-') {
                    return None;
                }
            }
            _ if word.strip_prefix("--silent=").is_some_and(silent) => {}
            _ if word.starts_with("--reporter=") && word != "--reporter=" => {}
            _ if word.is_empty() || word.starts_with('-') || line_filter(word) => return None,
            _ => filters.push(word.to_owned()),
        }
    }
    Some(Command::Vitest(filters))
}

fn node(words: &[&str], projects: &[NodeProject<'_>]) -> Option<Command> {
    let at = words.iter().position(|w| *w == "--test")?;
    let args = &words[at + 1..];
    if args.is_empty() {
        return None;
    }
    let project = projects.iter().find(|p| {
        p.node.unwrap_or("node") == words[0]
            && matches!(p.cwd, None | Some("" | "."))
            && !p.has_env
            && p.argv == &words[1..at.max(1)]
    })?;
    let files = if project.include == args {
        Vec::new()
    } else {
        if args
            .iter()
            .any(|s| s.starts_with('-') || s.contains(['*', '?', '[', ']', '{', '}']))
        {
            return None;
        }
        args.iter().map(|s| (*s).to_owned()).collect()
    };
    Some(Command::Node {
        project: project.name.to_owned(),
        files,
    })
}

fn output_flag(s: &str) -> bool {
    fn only(s: &str, alphabet: &str) -> bool {
        !s.is_empty() && s.chars().all(|c| alphabet.contains(c))
    }
    s.strip_prefix('-').is_some_and(|s| only(s, "qvs"))
        || s.strip_prefix("-r").is_some_and(|s| only(s, "fEsxXpPaAwN"))
        || matches!(
            s.strip_prefix("--tb="),
            Some("auto" | "long" | "short" | "line" | "native" | "no")
        )
}

fn pytest(words: &[&str], here: &Python<'_>) -> Option<Command> {
    let p = &here.project;
    if p.has_env {
        return None;
    }
    let env = |name: &str| {
        words[0].contains('/')
            && here.environment.is_some_and(|dir| {
                absolute(p.dir, words[0]) == absolute(dir, &format!("bin/{name}"))
            })
    };
    let args = match words {
        ["uv", "run", "pytest", rest @ ..] => rest,
        [first, "-m", "pytest", rest @ ..] if *first == "python" || env("python") => rest,
        [first, rest @ ..] if *first == "pytest" || env("pytest") => rest,
        _ => return None,
    };
    let mut paths = Vec::new();
    for word in args.strip_prefix(p.args)? {
        if output_flag(word) {
            continue;
        }
        let path = word.split("::").next()?;
        if word.starts_with('-') || path.is_empty() {
            return None;
        }
        paths.push(absolute(p.dir, path));
    }
    Some(Command::Pytest {
        project: p.name.to_owned(),
        paths,
    })
}

fn jest(words: &[&str], here: &Jest<'_>) -> Option<Command> {
    let p = &here.project;
    if p.has_env {
        return None;
    }
    let script_words;
    let bare = matches!(words, ["npm" | "pnpm", "test"]);
    let words = if bare {
        script_words = script("test", here.scripts)?;
        &refs(&script_words)[..]
    } else {
        words
    };
    let args = match words {
        ["jest", rest @ ..] | ["npx", "jest", rest @ ..] | ["pnpm", "exec", "jest", rest @ ..] => {
            rest
        }
        [s, rest @ ..]
            if s.contains('/')
                && absolute(p.dir, s) == absolute(p.dir, "node_modules/.bin/jest") =>
        {
            rest
        }
        _ => return None,
    };
    let mut paths = Vec::new();
    for &word in args.strip_prefix(p.args)? {
        if matches!(
            word,
            "--verbose" | "--silent" | "--no-color" | "--colors" | "--ci" | "--runInBand"
        ) {
            continue;
        }
        if bare || here.filtered || word.is_empty() || word.starts_with('-') {
            return None;
        }
        paths.push(word.to_owned());
    }
    Some(Command::Jest {
        project: p.name.to_owned(),
        dir: p.dir.to_owned(),
        paths,
    })
}

fn refs(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).collect()
}

/// Resolve the tool's real cwd before calling. Reject a missing or foreign cwd.
pub fn recognize(text: &str, ctx: &Context<'_>) -> Option<Command> {
    let root = ctx.root;
    if !root.starts_with('/') || (ctx.cwd != root && !ctx.cwd.starts_with(&format!("{root}/"))) {
        return None;
    }
    let words = split(text)?;
    let words = refs(&words);
    if ctx.cwd == root {
        let name = match words.as_slice() {
            ["npm", "test"] => Some("test"),
            ["npm", "run", name] => Some(*name),
            _ => None,
        };
        let command = vitest(&words)
            .or_else(|| vitest(&refs(&script(name?, ctx.scripts)?)))
            .or_else(|| node(&words, ctx.node));
        if command.is_some() {
            return command;
        }
    }
    let mut py = ctx.pytest.iter().filter(|h| h.project.real_dir == ctx.cwd);
    if let (Some(here), None) = (py.next(), py.next())
        && let Some(c) = pytest(&words, here)
    {
        return Some(c);
    }
    let mut js = ctx
        .jest
        .iter()
        .filter(|h| h.discoverable && h.project.real_dir == ctx.cwd);
    let (Some(here), None) = (js.next(), js.next()) else {
        return None;
    };
    jest(&words, here)
}
