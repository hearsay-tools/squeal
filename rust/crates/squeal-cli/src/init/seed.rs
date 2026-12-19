//! The node:test seed reads scripts as data. Never execute a shell to split words.
use crate::setup::s;
use squeal_json::{Object, Value, parse};
use squeal_policy::InputMatcher;
use std::{collections::HashSet, fs, path::Path};

#[derive(Default)]
pub(crate) struct Seed {
    pub projects: Vec<Value>,
    pub notes: Vec<String>,
    pub templates: Vec<Value>,
}

fn words(text: &str) -> Result<Vec<String>, &'static str> {
    let mut args = vec![];
    let mut word: Option<String> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' | '\'' => {
                let quoted: String = chars.by_ref().take_while(|q| *q != c).collect();
                // `take_while` consumes the closing quote. Check the original suffix too.
                let end = text.len() - chars.as_str().len();
                if !text[..end].ends_with(c) || end < quoted.len() + 2 {
                    return Err("an unclosed quote");
                }
                if c == '"' && quoted.contains(['$', '`', '\\']) {
                    return Err("a shell expansion");
                }
                word.get_or_insert_default().push_str(&quoted);
            }
            '|' => return Err("a pipe"),
            '&' | ';' | '(' | ')' => return Err("a chain"),
            '<' | '>' => return Err("a redirection"),
            '$' | '`' | '\\' => return Err("a shell expansion"),
            c if c.is_whitespace() => args.extend(word.take()),
            _ => word.get_or_insert_default().push(c),
        }
    }
    args.extend(word);
    Ok(args)
}
const FLAGS: &str = "--import --require -r --loader --experimental-loader --conditions -C --env-file --env-file-if-exists --input-type --title --disable-warning --redirect-warnings --unhandled-rejections --experimental-config-file --watch-path --test-reporter --test-reporter-destination --test-name-pattern --test-skip-pattern --test-concurrency --test-timeout --test-shard --test-isolation --test-global-setup --test-coverage-include --test-coverage-exclude";

pub(crate) fn script(text: &str) -> Result<(Vec<String>, Vec<String>), &'static str> {
    let words = words(text)?;
    let first = words.first().map_or("", String::as_str);
    if first.split_once('=').is_some_and(|(key, _)| {
        !key.is_empty()
            && !key.starts_with(|c: char| c.is_ascii_digit())
            && key.chars().all(|c| c == '_' || c.is_ascii_alphanumeric())
    }) {
        return Err("an environment assignment");
    }
    if first != "node" {
        return Err("a command other than node");
    }
    let at = words
        .iter()
        .position(|w| w == "--test")
        .ok_or("no --test of its own")?;
    for i in 1..at {
        if !words[i].starts_with('-') && !FLAGS.split_whitespace().any(|f| words[i - 1] == f) {
            return Err("a script or argument before --test");
        }
    }
    let include = &words[at + 1..];
    if include.is_empty() {
        return Err("no test-file glob");
    }
    if include.iter().any(|g| g.starts_with('-')) {
        return Err("a flag after --test");
    }
    if include
        .iter()
        .any(|g| InputMatcher::new([&g.into()]).is_err())
    {
        return Err("a glob Squeal cannot use");
    }
    Ok((words[1..at].to_vec(), include.to_vec()))
}

fn workspaces(root: &Path, v: &Value) -> Result<Vec<String>, String> {
    let globs = v
        .get("packages")
        .unwrap_or(v)
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter_map(|g| {
            let glob = g
                .trim_start_matches('!')
                .trim_start_matches("./")
                .trim_end_matches('/');
            let prefix = glob
                .split('/')
                .take_while(|s| !s.contains(['*', '?', '[', '{']))
                .collect::<Vec<_>>()
                .join("/");
            let depth = if glob.contains("**") {
                usize::MAX
            } else {
                glob.split('/').count()
            };
            Some((
                g.starts_with('!'),
                prefix,
                depth,
                InputMatcher::new([&glob.into()]).ok()?,
            ))
        })
        .collect::<Vec<_>>();
    let mut stack = vec![(String::new(), 0)];
    let mut dirs = vec![];
    while let Some((dir, d)) = stack.pop() {
        if !globs.iter().any(|(neg, _, max, _)| !*neg && d < *max) {
            continue;
        }
        for entry in fs::read_dir(root.join(&dir)).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.')
                || name == "node_modules"
                || !entry.file_type().map_err(|e| e.to_string())?.is_dir()
            {
                continue;
            }
            let path = if dir.is_empty() {
                name
            } else {
                format!("{dir}/{name}")
            };
            if !globs.iter().any(|(neg, prefix, max, _)| {
                !*neg
                    && d < *max
                    && (Path::new(&path).starts_with(prefix)
                        || Path::new(prefix).starts_with(&path))
            }) {
                continue;
            }
            let hit = |excluded| {
                globs
                    .iter()
                    .any(|(neg, _, _, pattern)| *neg == excluded && pattern.matches(&path))
            };
            if hit(false) && !hit(true) && entry.path().join("package.json").exists() {
                dirs.push(path.clone());
            }
            stack.push((path, d + 1));
        }
    }
    dirs.sort();
    Ok(dirs)
}

pub(crate) fn read(root: &Path) -> Result<Seed, String> {
    let mut seed = Seed::default();
    let mut found = vec![];
    let mut dirs = vec![String::new()];
    while let Some(dir) = dirs.pop() {
        let where_ = if dir.is_empty() {
            "package.json".into()
        } else {
            format!("{dir}/package.json")
        };
        let path = root.join(&where_);
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let Ok(Value::Object(pkg)) = parse(&text) else {
            seed.notes.push(format!(
                "{where_} is not a JSON object; no nodeTest project seeded from it"
            ));
            continue;
        };
        if dir.is_empty()
            && let Some(ws) = pkg.get("workspaces")
        {
            dirs.extend(workspaces(root, ws)?.into_iter().rev());
        }
        if let Some(Value::Object(scripts)) = pkg.get("scripts") {
            for (name, t) in scripts.iter() {
                let text = s(t);
                if text.match_indices("--test").any(|(at, _)| {
                    !text[at + 6..]
                        .starts_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
                }) {
                    found.push((dir.clone(), where_.clone(), name.to_string(), script(text)));
                }
            }
        }
    }
    let mut taken = HashSet::new();
    for (dir, where_, id, result) in &found {
        let duplicate = found
            .iter()
            .filter(|(_, _, key, parsed)| key == id && (result.is_err() || parsed.is_ok()))
            .count()
            > 1;
        let name = if !dir.is_empty() && duplicate {
            format!("{dir}:{id}")
        } else {
            id.clone()
        };
        let mut entry = Object::new();
        entry.insert("name", &name);
        if !dir.is_empty() {
            entry.insert("cwd", dir);
        }
        match result {
            Ok((argv, include)) => {
                seed.notes
                    .push(format!("seeded nodeTest project \"{name}\" from {where_}"));
                taken.insert(name);
                entry.insert("argv", argv);
                entry.insert("include", include);
                seed.projects.push(entry.into());
            }
            Err(e) => {
                seed.notes.push(format!("script \"{id}\" in {where_} is not `node [flags...] --test <globs...>` ({e}); add its nodeTest entry by hand from the template below"));
                entry.insert("argv", squeal_json::array![]);
                entry.insert("include", vec!["<test-file glob>"]);
                seed.templates.push(entry.into());
            }
        }
    }
    for value in &mut seed.templates {
        let name = s(&value["name"]);
        if taken.insert(name.to_owned()) {
            continue;
        }
        let base = format!("{}:{name}", value["cwd"].as_str().unwrap_or("root"));
        let mut name = base.clone();
        let mut n = 2;
        while !taken.insert(name.clone()) {
            name = format!("{base}-{n}");
            n += 1;
        }
        if let Value::Object(o) = value {
            o.insert("name", name);
        }
    }
    Ok(seed)
}
