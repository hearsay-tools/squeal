//! tsx selects one config for the process, not the nearest to each importer.
use squeal_json::Value;
use std::{
    collections::HashSet,
    fs,
    path::{Component, Path, PathBuf},
};

pub(super) fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        if component == Component::ParentDir {
            out.pop();
        } else {
            out.push(component);
        }
    }
    out
}

/// Ignore comments and trailing commas outside strings. A missing or malformed
/// config supplies no options, but remains a read of the resolution.
pub(super) fn read_json(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    if let Ok(value) = squeal_json::parse(&text) {
        return Some(value);
    }
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                out.push(c);
                while let Some(ch) = chars.next() {
                    out.push(ch);
                    if ch == '\\' {
                        out.push(chars.next()?);
                    } else if ch == '"' {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'/') => {
                chars.find(|c| *c == '\n');
                out.push('\n');
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                loop {
                    if chars.next()? == '*' && chars.next_if_eq(&'/').is_some() {
                        break;
                    }
                }
            }
            '}' | ']' => {
                if let Some(prefix) = out.trim_end().strip_suffix(',') {
                    out.truncate(prefix.len());
                }
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    squeal_json::parse(&out).ok()
}

fn locate(dir: &Path, base: &str) -> Option<PathBuf> {
    let package = !base.starts_with(['.', '/']);
    for at in dir.ancestors() {
        let file = if package {
            at.join("node_modules").join(base)
        } else {
            normalize(&at.join(base))
        };
        if file.is_file() {
            return Some(file);
        }
        let json = file.with_added_extension("json");
        if json.is_file() {
            return Some(json);
        }
        if !package {
            break;
        }
        let config = file.join("tsconfig.json");
        if config.is_file() {
            return Some(config);
        }
    }
    None
}

#[derive(Default)]
pub(super) struct Tsconfig {
    pub files: Vec<PathBuf>,
    base_url: Option<PathBuf>,
    paths: Vec<(String, Vec<String>)>,
}

impl Tsconfig {
    pub fn from_cwd(root: &Path, cwd: &Path, explicit: Option<&Path>) -> Self {
        let file = explicit
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| normalize(&cwd.join(p)))
            .or_else(|| {
                cwd.ancestors()
                    .take_while(|dir| dir.starts_with(root))
                    .map(|dir| dir.join("tsconfig.json"))
                    .find(|p| p.is_file())
            });
        let mut config = Self::default();
        let Some(file) = file else { return config };
        let mut paths_dir = None;
        let mut active = HashSet::new();
        // Apply each config after all its bases, in declaration order. A
        // back-edge is ignored only while its destination is being loaded.
        let mut pending = vec![(file, None)];
        while let Some((file, options)) = pending.pop() {
            let Some(dir) = file.parent() else { continue };
            if let Some(Value::Object(options)) = options {
                active.remove(&file);
                if let Some(base) = options.get("baseUrl").and_then(Value::as_str) {
                    config.base_url = Some(normalize(&dir.join(base)));
                }
                if let Some(paths) = options.get("paths").and_then(Value::as_object) {
                    paths_dir = Some(dir.to_owned());
                    config.paths = paths
                        .iter()
                        .filter_map(|(key, values)| {
                            Some((
                                key.as_str()?.to_owned(),
                                values
                                    .as_array()?
                                    .iter()
                                    .filter_map(Value::as_str)
                                    .map(str::to_owned)
                                    .collect(),
                            ))
                        })
                        .collect();
                }
                continue;
            }
            if !active.insert(file.clone()) {
                continue;
            }
            config.files.push(file.clone());
            let json = read_json(&file).unwrap_or(Value::Null);
            let options = json["compilerOptions"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            pending.push((file.clone(), Some(Value::Object(options))));
            let bases = &json["extends"];
            let bases = bases
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_else(|| std::slice::from_ref(bases));
            for base in bases.iter().rev().filter_map(Value::as_str) {
                if let Some(path) = locate(dir, base) {
                    pending.push((path, None));
                }
            }
        }
        if let Some(dir) = config.base_url.as_ref().or(paths_dir.as_ref()) {
            for (_, targets) in &mut config.paths {
                for target in targets {
                    *target = normalize(&dir.join(&*target))
                        .to_string_lossy()
                        .into_owned();
                }
            }
        }
        config
    }

    pub fn candidates(&self, name: &str) -> Vec<String> {
        if is_path(name) || name == "." {
            return vec![];
        }
        let mut best = None;
        for (pattern, targets) in &self.paths {
            if let Some((prefix, suffix)) = pattern.split_once('*') {
                if let Some(star) = name
                    .strip_prefix(prefix)
                    .and_then(|s| s.strip_suffix(suffix))
                    && best.is_none_or(|(len, _, _)| prefix.len() > len)
                {
                    best = Some((prefix.len(), star, targets));
                }
            } else if pattern == name {
                return targets.clone();
            }
        }
        if let Some((_, star, targets)) = best {
            return targets.iter().map(|t| t.replacen('*', star, 1)).collect();
        }
        self.base_url
            .iter()
            .map(|p| p.join(name).to_string_lossy().into_owned())
            .collect()
    }
}

fn is_path(name: &str) -> bool {
    name.starts_with('/')
        || name.starts_with("./")
        || name.starts_with("..")
        || (name.starts_with('.') && name.as_bytes().get(2) == Some(&b'/'))
        || ["node:", "file:", "data:"].iter().any(|prefix| {
            name.get(..5)
                .is_some_and(|s| s.eq_ignore_ascii_case(prefix))
        })
        || name.split_once("://").is_some_and(|(scheme, _)| {
            scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
        })
}

pub(super) fn tsx_specifier(name: &str, require: bool) -> &str {
    if name
        .get(..5)
        .is_some_and(|s| s.eq_ignore_ascii_case("data:"))
    {
        return name;
    }
    let name = name.split('?').next().unwrap();
    if !require && is_path(name) {
        name.split('#').next().unwrap()
    } else {
        name
    }
}
