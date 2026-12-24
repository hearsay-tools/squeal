//! The subset of pnpm 9-format YAML accepted by `pnpm-lockfile.ts`. An
//! unknown layout must key by the whole install, not a partial graph.
use crate::js::{is_js_whitespace, js_trim};
use std::collections::{HashMap, HashSet};

pub(super) type Edges = HashMap<String, String>;

#[derive(Default)]
pub(super) struct Lock {
    pub importers: HashMap<String, Edges>,
    pub snapshots: HashMap<String, Edges>,
    pub integrity: HashMap<String, String>,
    /// Packages whose files come from a folder.
    pub directories: HashSet<String>,
}

pub(super) fn without_linked_specifiers(text: &str) -> String {
    let mut lines = text.split('\n').peekable();
    let mut kept = vec![];
    while let Some(line) = lines.next() {
        let body = line.trim_start_matches(' ');
        let indent = &line[..line.len() - body.len()];
        if !indent.is_empty()
            && body.starts_with("specifier: ")
            && lines
                .peek()
                .and_then(|next| next.strip_prefix(indent))
                .is_some_and(|next| next.starts_with("version: link:"))
        {
            continue;
        }
        kept.push(line);
    }
    kept.join("\n")
}

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Part {
    #[default]
    Skip,
    Packages,
    Importers,
    Snapshots,
}

#[derive(Default)]
struct Reader {
    lock: Lock,
    snapshot_order: Vec<String>,
    version: bool,
    part: Part,
    current: Option<String>,
    reading: bool,
    dependency: String,
}

pub(super) fn parse(text: &str) -> Option<(Lock, Vec<String>)> {
    let mut reader = Reader::default();
    for line in text.split('\n') {
        let body = line.trim_start_matches(' ');
        let indent = line.len() - body.len();
        if body.is_empty() || body.starts_with('#') {
            continue;
        }
        if body.starts_with(is_js_whitespace) || !indent.is_multiple_of(2) {
            return None;
        }
        match (indent, reader.part) {
            (0, _) => reader.top(body)?,
            (_, Part::Skip) => (),
            (_, Part::Packages) => reader.package(indent, body)?,
            _ => reader.entry(indent, body)?,
        }
    }
    let lock = reader.lock;
    (reader.version
        && lock.importers.contains_key(".")
        && lock
            .importers
            .values()
            .all(|deps| deps.values().all(|v| !v.is_empty())))
    .then_some((lock, reader.snapshot_order))
}

impl Reader {
    fn top(&mut self, body: &str) -> Option<()> {
        let (key, value) = pair(body)?;
        self.part = match key.as_str() {
            "lockfileVersion" => {
                let minor = value.strip_prefix("9.")?;
                if minor.is_empty() || !minor.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                self.version = true;
                Part::Skip
            }
            "settings"
            | "catalogs"
            | "overrides"
            | "packageExtensionsChecksum"
            | "pnpmfileChecksum"
            | "patchedDependencies"
            | "ignoredOptionalDependencies"
            | "time" => Part::Skip,
            "packages" if value.is_empty() => Part::Packages,
            "importers" if value.is_empty() => Part::Importers,
            "snapshots" if value.is_empty() => Part::Snapshots,
            _ => return None,
        };
        self.current = None;
        self.reading = false;
        Some(())
    }

    fn package(&mut self, indent: usize, body: &str) -> Option<()> {
        if indent > 4 {
            return Some(());
        }
        let (key, value) = pair(body)?;
        if indent == 2 {
            if !value.is_empty() {
                return None;
            }
            self.current = Some(key);
        } else if key == "resolution" {
            let fields = value.strip_prefix('{')?;
            if let Some(hash) = integrity(fields) {
                self.lock
                    .integrity
                    .insert(self.current.clone().unwrap_or_default(), hash.to_owned());
            } else if fields
                .trim_end_matches('}')
                .split(", ")
                .any(|field| field == "type: directory")
            {
                let id = self.current.clone().unwrap_or_default();
                self.lock.directories.insert(id);
            }
        } else if !matches!(
            key.as_str(),
            "bundledDependencies"
                | "cpu"
                | "deprecated"
                | "engines"
                | "hasBin"
                | "libc"
                | "name"
                | "os"
                | "peerDependencies"
                | "peerDependenciesMeta"
                | "version"
        ) {
            return None;
        }
        Some(())
    }

    fn entry(&mut self, indent: usize, body: &str) -> Option<()> {
        if indent > 4 && !self.reading {
            return Some(());
        }
        let importer = self.part == Part::Importers;
        if indent > (if importer { 8 } else { 6 }) || body.starts_with("- ") {
            return None;
        }
        let (key, value) = pair(body)?;
        let entries = if importer {
            &mut self.lock.importers
        } else {
            &mut self.lock.snapshots
        };
        if indent == 2 {
            if !matches!(value.as_str(), "" | "{}") {
                return None;
            }
            if entries.insert(key.clone(), Edges::new()).is_none() && !importer {
                self.snapshot_order.push(key.clone());
            }
            self.current = Some(key);
            self.reading = false;
            return Some(());
        }
        let edges = entries.get_mut(self.current.as_ref()?)?;
        if indent == 4 {
            self.reading = match key.as_str() {
                "dependencies" | "optionalDependencies" => true,
                "devDependencies" if importer => true,
                "dependenciesMeta" | "publishDirectory" if importer => false,
                "transitivePeerDependencies" | "optional" | "id" if !importer => false,
                _ => return None,
            };
            return (!self.reading || value.is_empty()).then_some(());
        }
        if !importer {
            return set_ref(edges, key, value);
        }
        if indent == 6 {
            if !value.is_empty() {
                return None;
            }
            edges.entry(key.clone()).or_default();
            self.dependency = key;
            return Some(());
        }
        match key.as_str() {
            "version" => set_ref(edges, self.dependency.clone(), value),
            "specifier" => Some(()),
            _ => None,
        }
    }
}

fn set_ref(edges: &mut Edges, key: String, value: String) -> Option<()> {
    if value.is_empty() || value.starts_with(['{', '[']) {
        return None;
    }
    let known = edges.entry(key).or_default();
    if !known.is_empty() && *known != value {
        return None;
    }
    *known = value;
    Some(())
}

// The last matching integrity in the one-line flow map (greedy JS pattern).
fn integrity(fields: &str) -> Option<&str> {
    for (at, key) in fields.rmatch_indices("integrity: ") {
        if at != 0 && !fields[..at].ends_with([' ', ',']) {
            continue;
        }
        let rest = &fields[at + key.len()..];
        if let Some(end) = rest.find([',', '}'])
            && end > 0
            && !rest[..end].contains(is_js_whitespace)
        {
            return Some(&rest[..end]);
        }
    }
    None
}

fn pair(body: &str) -> Option<(String, String)> {
    let (key, rest) = if body.starts_with('\'') {
        quoted(body)?
    } else {
        let at = body
            .find(": ")
            .or_else(|| body.strip_suffix(':').map(str::len))?;
        if at == 0 || body.starts_with('"') {
            return None;
        }
        (body[..at].to_owned(), &body[at..])
    };
    let value = js_trim(
        rest.strip_prefix(':')
            .filter(|v| v.is_empty() || v.starts_with(' '))?,
    );
    if value.starts_with('"') {
        return None;
    }
    if value.starts_with('\'') {
        let (v, suffix) = quoted(value)?;
        return suffix.is_empty().then_some((key, v));
    }
    Some((key, value.to_owned()))
}

fn quoted(text: &str) -> Option<(String, &str)> {
    let mut tail = text.strip_prefix('\'')?;
    let mut result = String::new();
    loop {
        let (part, after) = tail.split_once('\'')?;
        result.push_str(part);
        let Some(more) = after.strip_prefix('\'') else {
            return Some((result, after));
        };
        result.push('\'');
        tail = more;
    }
}
