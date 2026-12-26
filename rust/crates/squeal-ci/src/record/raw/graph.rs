//! A node:test file's own process must load its entry. Disjoint load
//! graphs count as direct inputs except where rooted in a preload.
use super::*;

pub(super) fn file_path(url: &str) -> Option<String> {
    let file = url.strip_prefix("file:")?.split(['#', '?']).next()?;
    let file = file
        .strip_prefix("//localhost/")
        .map(|s| format!("/{s}"))
        .unwrap_or_else(|| file.strip_prefix("//").unwrap_or(file).into());
    if !file.starts_with('/') {
        return None;
    }
    let mut bytes = file.as_bytes().iter().copied();
    let mut path = vec![];
    while let Some(c) = bytes.next() {
        if c == b'%' {
            let hi = char::from(bytes.next()?).to_digit(16)?;
            let lo = char::from(bytes.next()?).to_digit(16)?;
            let byte = (hi * 16 + lo) as u8;
            if byte == b'/' {
                return None;
            }
            path.push(byte);
        } else {
            path.push(c)
        }
    }
    String::from_utf8(path).ok()
}
// As in node-test/run/observed.ts, a folder load also reads the manifest
// and the files Node would prefer over the folder, even when absent.
fn folder_inputs(specifier: &str, parent: Option<&str>, url: &str) -> Vec<String> {
    let target = Path::new(specifier);
    let asked = if target.is_absolute() {
        normalize(target)
    } else if matches!(specifier.split('/').next(), Some("." | "..")) {
        let Some(parent) = parent.and_then(file_path) else {
            return vec![];
        };
        let Some(dir) = Path::new(&parent).parent() else {
            return vec![];
        };
        normalize(&dir.join(target))
    } else {
        return vec![];
    };
    let Some(loaded) = file_path(url) else {
        return vec![];
    };
    let asked = asked.to_str().unwrap();
    if matches!(
        loaded.strip_prefix(asked),
        Some("" | ".js" | ".json" | ".node")
    ) || !Path::new(asked).is_dir()
    {
        return vec![];
    }
    let mut inputs = vec![format!("{asked}/package.json")];
    if !matches!(specifier.rsplit('/').next(), Some("" | "." | "..")) {
        inputs.extend(["js", "json", "node"].map(|ext| format!("{asked}.{ext}")));
    }
    inputs
}

struct Edge<'a> {
    url: &'a str,
    parent: Option<&'a str>,
    preload: bool,
    inputs: Vec<String>,
}
fn paths<'a>(
    root: &Path,
    edges: &[&Edge<'a>],
    entry: Option<&'a str>,
) -> (Vec<String>, Vec<String>) {
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    let loaded = edges.iter().map(|e| e.url).collect::<HashSet<_>>();
    let mut files = entry.into_iter().collect::<Vec<_>>();
    let mut preloads = vec![];
    for e in edges {
        if let Some(parent) = e.parent {
            children.entry(parent).or_default().push(e.url);
        }
        if Some(e.url) == entry || e.parent.is_some_and(|p| loaded.contains(p)) {
            continue;
        }
        if e.preload {
            preloads.push(e.url)
        } else {
            files.push(e.url)
        }
    }
    let reach = |mut stack: Vec<&'a str>, preload: bool| {
        let mut seen = HashSet::new();
        while let Some(url) = stack.pop() {
            if seen.insert(url)
                && let Some(kids) = children.get(url)
            {
                stack.extend(kids);
            }
        }
        // The same module can be loaded by file and by folder from different
        // roots. Attribute the extra inputs to the asking edge, not its URL.
        let inputs = edges
            .iter()
            .filter(|e| {
                e.parent.is_some_and(|p| seen.contains(p))
                    || (Some(e.url) != entry
                        && !e.parent.is_some_and(|p| loaded.contains(p))
                        && e.preload == preload)
            })
            .flat_map(|e| &e.inputs)
            .filter_map(|p| project_path(root, p));
        sorted_unique(
            seen.iter()
                .filter_map(|url| project_path(root, &file_path(url)?))
                .chain(inputs),
        )
    };
    (reach(files, false), reach(preloads, true))
}
pub(super) fn closure(
    root: &Path,
    absolute: &Path,
    graphs: &[String],
    preloads: &HashSet<&str>,
) -> Option<(Value, Vec<String>)> {
    let entry = absolute.canonicalize().unwrap_or_else(|_| absolute.into());
    let is_entry = |url: &str| {
        !url.contains(['?', '#']) && file_path(url).is_some_and(|p| Path::new(&p) == entry)
    };
    let mut written = HashSet::new();
    let lines = graphs
        .iter()
        .map(|g| g.lines().filter_map(|s| parse(s).ok()).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let mut edges = Vec::new();
    let mut direct = HashSet::new();
    let mut first = None;
    for graph in &lines {
        let mut own = vec![];
        for v in graph {
            if let Some(p) = v["written"].as_str() {
                written.insert(p.to_owned());
            }
            let Some(url) = v["url"].as_str() else {
                continue;
            };
            let preload = v["preload"].as_bool() == Some(true)
                || v["specifier"]
                    .as_str()
                    .is_some_and(|s| preloads.contains(s));
            let parent = v["parent"].as_str();
            own.push(Edge {
                url,
                parent,
                inputs: folder_inputs(text(&v["specifier"]), parent, url),
                preload,
            });
        }
        if let Some(found) = own
            .iter()
            .flat_map(|e| [Some(e.url), e.parent])
            .flatten()
            .find(|url| is_entry(url))
        {
            first = Some(found);
        } else {
            direct.extend(paths(root, &own.iter().collect::<Vec<_>>(), None).0);
        }
        edges.extend(own);
    }
    let (loaded, preloads) = paths(root, &edges.iter().collect::<Vec<_>>(), Some(first?));
    let mut observed = object! {"paths"=>&loaded,"directories"=>array![]};
    nonempty(
        &mut observed,
        "direct",
        loaded
            .iter()
            .filter(|p| direct.contains(*p))
            .cloned()
            .collect(),
    );
    nonempty(
        &mut observed,
        "written",
        observe::written_above(root, &loaded, &written),
    );
    Some((observed, preloads))
}
