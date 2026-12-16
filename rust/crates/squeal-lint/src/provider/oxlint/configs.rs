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
fn config_in(root: &Path, dir: &str) -> Result<Option<String>, LintOff> {
    for name in NAMES {
        let path = Path::new(dir).join(name).display().to_string();
        if source::optional(root, &path)?.is_some() {
            return Ok(Some(path));
        }
    }
    Ok(None)
}
fn above(root: &Path) -> Option<String> {
    root.ancestors().enumerate().skip(1).find_map(|(n, dir)| {
        NAMES
            .iter()
            .find(|name| dir.join(name).symlink_metadata().is_ok())
            .map(|name| format!("{}{name}", "../".repeat(n)))
    })
}
#[derive(Default)]
pub(super) struct Folders(HashMap<String, Option<String>>);
impl Folders {
    pub fn chain(
        &mut self,
        root: &Path,
        path: &str,
    ) -> Result<Vec<(String, Option<String>)>, LintOff> {
        let mut chain = Vec::new();
        for dir in Path::new(path).ancestors().skip(1) {
            let here = dir.to_string_lossy().into_owned();
            if !self.0.contains_key(&here) {
                self.0.insert(here.clone(), config_in(root, &here)?);
            }
            let config = &self.0[&here];
            chain.push((here, config.clone()));
            if config.is_some() {
                break;
            }
        }
        Ok(chain)
    }
    pub fn inputs(
        &mut self,
        root: &Path,
        path: &str,
        configs: &ConfigSet,
    ) -> Result<String, LintOff> {
        let chain = self.chain(root, path)?;
        if let Some((_, Some(name))) = chain.last()
            && !configs.hashes.contains_key(name)
        {
            return Err(source::unavailable(name));
        }
        Ok(to_string(&object! {"chain"=>chain}))
    }
}
fn inventory(options: &OxlintOptions) -> Result<Vec<String>, LintOff> {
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
        let path = dir.to_string_lossy();
        let folder =
            source::lookup(&options.root, &path).map_err(|_| source::unavailable(&path))?;
        let entries =
            rustix::fs::Dir::read_from(&folder).map_err(|_| source::unavailable(&path))?;
        for entry in entries {
            let entry = entry.map_err(|_| source::unavailable(&path))?;
            let Ok(name) = entry.file_name().to_str() else {
                continue;
            };
            if matches!(name, "." | ".." | ".git" | "node_modules") {
                continue;
            }
            let rel = dir.join(name);
            let path = rel.to_string_lossy();
            if NAMES.contains(&name) {
                files.push(path.into_owned());
            } else if entry.file_type() == rustix::fs::FileType::Directory
                && !ignored.contains(path.as_ref())
            {
                todo.push(rel);
            }
        }
    }
    Ok(files)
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
fn sibling(path: &str, entry: &str) -> Result<String, LintOff> {
    if entry.is_empty() || entry.starts_with('/') || entry.ends_with('/') {
        return Err(source::unavailable(path));
    }
    let mut descending = false;
    let mut parts: Vec<_> = path.split('/').collect();
    parts.pop();
    for part in entry.split('/') {
        match part {
            "" | "." => {}
            // Only collapse parents of the already pinned config directory.
            ".." if !descending && !parts.is_empty() => {
                parts.pop();
            }
            ".." => return Err(source::unavailable(entry)),
            _ => {
                descending = true;
                parts.push(part);
            }
        }
    }
    Ok(parts.join("/"))
}
#[derive(Clone, Default)]
pub(super) struct ConfigSet {
    pub hashes: BTreeMap<String, String>,
    pub files: Vec<String>,
    pub closure: Vec<String>,
    pub import_plugin: bool,
    pub javascript: bool,
    pub above: Option<String>,
    pub has_root: bool,
}
impl ConfigSet {
    pub fn scan(options: &OxlintOptions, format: ObjectFormat) -> Result<Self, LintOff> {
        let root = &options.root;
        let mut files = inventory(options)?;
        let has_root = files.iter().any(|p| !p.contains('/'));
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
            let bytes = source::read(root, &path).map_err(|_| source::unavailable(&path))?;
            facts.hashes.insert(path.clone(), blob_hash(&bytes, format));
            if path.ends_with(".ts") || path.ends_with(".mts") {
                facts.import_plugin = true;
                facts.javascript = true;
                continue;
            }
            let text = std::str::from_utf8(&bytes).map_err(|_| source::unavailable(&path))?;
            let json = parse(&strip_jsonc(text))
                .ok()
                .filter(|v| v.as_object().is_some())
                .ok_or_else(|| source::unavailable(&path))?;
            if let Some(extends) = json.get("extends") {
                for entry in extends
                    .as_array()
                    .ok_or_else(|| source::unavailable(&path))?
                {
                    todo.push(sibling(
                        &path,
                        entry.as_str().ok_or_else(|| source::unavailable(&path))?,
                    )?);
                }
            }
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
            for plugin in strings(&json["jsPlugins"]).filter(|p| p.starts_with('.')) {
                let file = sibling(&path, plugin)?;
                facts
                    .hashes
                    .insert(file.clone(), disk(root, &file, format)?);
                facts.closure.push(file);
            }
        }
        facts.closure.extend(seen);
        let configs: HashSet<_> = files.iter().collect();
        facts.closure.retain(|p| !configs.contains(p));
        facts.closure = squeal_keys::js::sorted_unique(facts.closure);
        for name in INPUTS {
            if let Some(bytes) = source::optional(root, name)? {
                facts.hashes.insert(name.into(), blob_hash(&bytes, format));
                files.push(name.into());
            }
        }
        squeal_keys::js::sort_utf16(&mut files);
        facts.files = files;
        Ok(facts)
    }

    pub fn hold(&self, held: &mut BTreeMap<String, LintHeld>) {
        for (path, hash) in &self.hashes {
            held.entry(path.clone()).or_insert_with(|| LintHeld {
                others: vec![hash.clone()],
                ..Default::default()
            });
        }
    }

    pub fn verify(&self, root: &Path, format: ObjectFormat) -> Result<(), LintOff> {
        for (path, hash) in &self.hashes {
            if disk(root, path, format)? != *hash {
                return Err(source::unavailable(path));
            }
        }
        for name in NAMES.into_iter().chain(INPUTS) {
            if !self.hashes.contains_key(name) && source::optional(root, name)?.is_some() {
                return Err(source::unavailable(name));
            }
        }
        Ok(())
    }
}
