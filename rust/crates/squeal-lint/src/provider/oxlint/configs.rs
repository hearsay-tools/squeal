//! Config inventory and the nearest-config chain included in each file key.
use super::*;
use squeal_json::{object, parse, to_string};
use std::collections::{HashMap, HashSet};

const NAMES: [&str; 4] = [
    ".oxlintrc.json",
    ".oxlintrc.jsonc",
    "oxlint.config.ts",
    "oxlint.config.mts",
];
const INPUTS: [&str; 2] = [".eslintignore", "oxlint-suppressions.json"];
pub fn is_oxlint_config_input(path: &str) -> bool {
    INPUTS.contains(&path) || NAMES.contains(&path.rsplit('/').next().unwrap_or_default())
}
fn config_in(root: &Path, dir: &str) -> Option<String> {
    NAMES
        .iter()
        .map(|n| Path::new(dir).join(n))
        .find(|p| root.join(p).exists())
        .map(|p| p.display().to_string())
}
fn above(root: &Path) -> Option<String> {
    root.ancestors()
        .enumerate()
        .skip(1)
        .find_map(|(n, dir)| config_in(dir, "").map(|name| format!("{}{name}", "../".repeat(n))))
}
#[derive(Default)]
pub(super) struct Folders(HashMap<String, Option<String>>);
impl Folders {
    pub fn chain(&mut self, root: &Path, path: &str) -> Vec<(String, Option<String>)> {
        let mut chain = Vec::new();
        for dir in Path::new(path).ancestors().skip(1) {
            let here = dir.to_string_lossy().into_owned();
            let config = self
                .0
                .entry(here.clone())
                .or_insert_with(|| config_in(root, &here));
            chain.push((here, config.clone()));
            if config.is_some() {
                break;
            }
        }
        chain
    }
    pub fn inputs(&mut self, root: &Path, path: &str) -> String {
        to_string(&object! {"chain"=>self.chain(root,path)})
    }
}
fn inventory(options: &OxlintOptions) -> Vec<String> {
    let args = [
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--directory",
        "-z",
    ];
    // If git cannot list ignores, walk more folders rather than lose an input.
    let out = options
        .spawn(
            Path::new("git"),
            args.into_iter().map(Into::into).collect(),
            None,
        )
        .ok()
        .filter(|p| p.code == Some(0))
        .map(|p| p.stdout)
        .unwrap_or_default();
    let ignored: HashSet<_> = out
        .split('\0')
        .filter_map(|s| s.strip_suffix('/'))
        .collect();
    let mut todo = vec![PathBuf::new()];
    let mut files = vec![];
    while let Some(dir) = todo.pop() {
        let Ok(entries) = fs::read_dir(options.root.join(&dir)) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let rel = dir.join(name);
            let path = rel.to_string_lossy();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                if !matches!(name, ".git" | "node_modules") && !ignored.contains(path.as_ref()) {
                    todo.push(rel);
                }
            } else if NAMES.contains(&name) {
                files.push(path.into_owned());
            }
        }
    }
    files
}
/// Keep strings intact, removing comments and only commas immediately before closing braces.
pub fn strip_jsonc(s: &str) -> String {
    let mut chars = s.chars().peekable();
    let mut out = String::new();
    let mut comma = None;
    while let Some(c) = chars.next() {
        if c == '/' && matches!(chars.peek(), Some('/' | '*')) {
            if chars.next() == Some('/') {
                while chars.next_if(|&c| c != '\n').is_some() {}
            } else {
                while let Some(c) = chars.next() {
                    if c == '*' && chars.next_if_eq(&'/').is_some() {
                        break;
                    }
                }
            }
            out.push(' ');
            continue;
        }
        if !squeal_keys::js::is_js_whitespace(c) {
            if matches!(c, ']' | '}')
                && let Some(i) = comma
            {
                out.remove(i);
            }
            comma = (c == ',').then_some(out.len());
        }
        out.push(c);
        if c == '"' {
            while let Some(ch) = chars.next() {
                out.push(ch);
                if ch == '"' {
                    break;
                }
                if ch == '\\'
                    && let Some(next) = chars.next()
                {
                    out.push(next);
                }
            }
        }
    }
    out
}
fn sibling(path: &str, entry: &str) -> String {
    let mut parts: Vec<_> = path.split('/').collect();
    parts.pop();
    for part in entry.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|s| *s != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}
#[derive(Clone, Default)]
pub(super) struct ConfigSet {
    pub files: Vec<String>,
    pub closure: Vec<String>,
    pub import_plugin: bool,
    pub javascript: bool,
    pub above: Option<String>,
    pub has_root: bool,
}
impl ConfigSet {
    pub fn scan(options: &OxlintOptions) -> Self {
        let root = &options.root;
        let mut files = inventory(options);
        let has_root = config_in(root, "").is_some();
        let mut facts = Self {
            has_root,
            above: if has_root { None } else { above(root) },
            ..Default::default()
        };
        let mut todo = files.clone();
        let mut seen = HashSet::new();
        while let Some(path) = todo.pop() {
            if !seen.insert(path.clone()) {
                continue;
            }
            if !(path.ends_with(".json") || path.ends_with(".jsonc")) {
                facts.import_plugin = true;
                facts.javascript = true;
                continue;
            }
            let Some(json) = source::read(root, &path)
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
                .and_then(|s| parse(&strip_jsonc(&s)).ok())
            else {
                continue;
            };
            for v in
                std::iter::once(&json).chain(json["overrides"].as_array().into_iter().flatten())
            {
                facts.import_plugin |= strings(&v["plugins"])
                    .any(|p| matches!(p, "import" | "eslint-plugin-import"))
                    || v["rules"].as_object().is_some_and(|o| {
                        o.iter()
                            .any(|(s, _)| s.as_str().is_some_and(|r| r.starts_with("import/")))
                    });
                facts.javascript |= strings(&v["jsPlugins"]).next().is_some();
            }
            facts.closure.extend(
                strings(&json["jsPlugins"])
                    .filter(|p| p.starts_with('.'))
                    .map(|s| sibling(&path, s)),
            );
            todo.extend(strings(&json["extends"]).map(|s| sibling(&path, s)));
        }
        facts.closure.extend(seen);
        let configs: HashSet<_> = files.iter().collect();
        facts.closure.retain(|p| !configs.contains(p));
        facts.closure = squeal_keys::js::sorted_unique(facts.closure);
        files.extend(
            INPUTS
                .iter()
                .filter(|n| root.join(n).exists())
                .map(|n| n.to_string()),
        );
        squeal_keys::js::sort_utf16(&mut files);
        facts.files = files;
        facts
    }
}
