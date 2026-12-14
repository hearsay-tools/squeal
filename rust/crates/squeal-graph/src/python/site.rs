//! Read environment files only. In particular never execute .pth lines.
use super::{
    DerivedRoots, Finder, MappedModule,
    derive::{clean, names},
    parse,
};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tree_sitter::Node;

pub(super) fn minor(s: &str) -> Option<String> {
    let (major, tail) = s.split_once('.')?;
    let n = tail.bytes().take_while(u8::is_ascii_digit).count();
    (!major.is_empty() && major.bytes().all(|c| c.is_ascii_digit()) && n > 0)
        .then(|| format!("{major}.{}", &tail[..n]))
}

pub(super) fn version(cfg: &str) -> Option<String> {
    let mut info = None;
    let mut ver = None;
    for (key, value) in cfg.lines().filter_map(|line| line.split_once('=')) {
        match key.trim().to_ascii_lowercase().as_str() {
            "version_info" => info = Some(value.trim()),
            "version" => ver = Some(value.trim()),
            _ => {}
        }
    }
    minor(info.or(ver)?)
}

fn site_packages(env: &Path, version: Option<&str>) -> Option<PathBuf> {
    let lib = env.join("lib");
    let mut candidates = names(&lib);
    if let Some(ver) = version
        && let named = format!("python{ver}")
        && candidates.contains(&named)
    {
        candidates = vec![named];
    }
    let mut sites = candidates
        .iter()
        .map(|name| lib.join(name).join("site-packages"))
        .filter(|p| p.is_dir());
    let site = sites.next()?;
    sites.next().is_none().then_some(site)
}

pub(super) fn roots(env: &Path, version: Option<&str>) -> DerivedRoots {
    let mut out = DerivedRoots::default();
    let Some(site) = site_packages(env, version) else {
        return out;
    };
    out.pth_paths.push(site.clone());
    for file in names(&site)
        .iter()
        .filter(|n| !n.starts_with('.') && n.ends_with(".pth"))
    {
        let text = match fs::read_to_string(site.join(file)) {
            Ok(text) => text,
            Err(e) => {
                out.notes
                    .push(format!("{}: {e}", site.join(file).display()));
                continue;
            }
        };
        for line in text.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            if line.starts_with("import ") || line.starts_with("import\t") {
                let module: String = line[6..]
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if module.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                    && let Ok(source) = fs::read_to_string(site.join(format!("{module}.py")))
                {
                    finder_literals(&source, &mut out.mapped);
                }
            } else {
                let path = clean(&site.join(line.trim_end()));
                if path.exists() && !out.pth_paths.contains(&path) {
                    out.pth_paths.push(path);
                }
            }
        }
    }
    out
}

fn string(node: Node<'_>, source: &str) -> Option<String> {
    if node.kind() != "string" {
        return None;
    }
    let raw = &source[node.byte_range()];
    let quote = raw.chars().next()?;
    if !matches!(quote, '\'' | '"') {
        return None;
    }
    let mut chars = raw.strip_prefix(quote)?.strip_suffix(quote)?.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        out.push(if c == '\\' { chars.next()? } else { c });
    }
    Some(out)
}

fn finder_literals(source: &str, out: &mut Vec<MappedModule>) {
    let Some(tree) = parse::parser().parse(source, None) else {
        return;
    };
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        let mut add = |a: Option<Node<'_>>, b: Option<Node<'_>>, finder| {
            if let Some(module) = a.and_then(|n| string(n, source))
                && let Some(path) = b.and_then(|n| string(n, source))
            {
                out.push(MappedModule {
                    module,
                    path: clean(Path::new(&path)),
                    finder,
                });
            }
        };
        if node.kind() == "assignment"
            && node
                .child_by_field_name("left")
                .is_some_and(|n| &source[n.byte_range()] == "MAPPING")
            && let Some(dict) = node
                .child_by_field_name("right")
                .filter(|n| n.kind() == "dictionary")
        {
            for pair in dict.named_children(&mut dict.walk()) {
                add(
                    pair.child_by_field_name("key"),
                    pair.child_by_field_name("value"),
                    Finder::Setuptools,
                );
            }
        } else if node.kind() == "call"
            && node
                .child_by_field_name("function")
                .is_some_and(|n| source[n.byte_range()].rsplit('.').next() == Some("map_module"))
            && let Some(args) = node.child_by_field_name("arguments")
            && args.named_child_count() == 2
        {
            add(args.named_child(0), args.named_child(1), Finder::Editables);
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}
