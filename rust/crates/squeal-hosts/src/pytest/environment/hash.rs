use super::{Config, Interpreter, Project, real, resolve, site::Files, text};
use squeal_json::{array, parse, to_string};
use squeal_keys::{
    digest::sha256_text,
    js::{compare_utf16, is_js_whitespace, sort_utf16},
};
use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    io,
    path::{Path, PathBuf},
};

const VARIABLES: [&str; 7] = [
    "PYTHONPATH",
    "PYTHONSAFEPATH",
    "PYTHONNOUSERSITE",
    "PYTEST_ADDOPTS",
    "PYTEST_PLUGINS",
    "PYTEST_DISABLE_PLUGIN_AUTOLOAD",
    "PY_IGNORE_IMPORTMISMATCH",
];
pub(super) type Vars = BTreeMap<OsString, OsString>;
pub(super) fn activate(mut vars: Vars, p: &Project, env: &Path) -> io::Result<Vars> {
    if vars
        .get(OsStr::new("SQUEAL_OWN_COMPILE_CACHE"))
        .is_some_and(|s| s == "1")
    {
        vars.remove(OsStr::new("SQUEAL_OWN_COMPILE_CACHE"));
        vars.remove(OsStr::new("NODE_COMPILE_CACHE"));
    }
    let mut foreign = vec![];
    for key in ["VIRTUAL_ENV", "CONDA_PREFIX", "PYTHONHOME"] {
        if let Some(value) = vars.remove(OsStr::new(key))
            && key != "PYTHONHOME"
        {
            foreign.push(PathBuf::from(value).join("bin"));
        }
    }
    for (name, value) in &p.env {
        vars.insert(name.into(), value.into());
    }
    let path = vars
        .get(OsStr::new("PATH"))
        .into_iter()
        .flat_map(std::env::split_paths)
        .filter(|s| !s.as_os_str().is_empty() && !foreign.contains(s));
    let path = std::env::join_paths(std::iter::once(env.join("bin")).chain(path))
        .map_err(io::Error::other)?;
    vars.insert("PATH".into(), path);
    vars.insert("VIRTUAL_ENV".into(), env.into());
    Ok(vars)
}

/// The sync fingerprint is deliberately *not* this portable key. uv.lock only matters after sync.
pub(super) fn hash(
    root: &Path,
    p: &Project,
    files: &Files,
    stems: &[(&str, &str)],
    python: &Interpreter,
    config: Option<&Config>,
    vars: &Vars,
) -> String {
    let mut roots = vec![text(root), text(&real(root))];
    roots.sort_by_key(|s| std::cmp::Reverse(s.len()));
    roots.dedup();
    let portable = |s: &str| roots.iter().fold(s.to_owned(), |s, r| portable_path(&s, r));
    let plain = |s: &str| unversioned(stems, s);
    let mut entries = files.entries.iter().map(|n| plain(n)).collect::<Vec<_>>();
    sort_utf16(&mut entries);
    let pth = files
        .pth
        .iter()
        .map(|(n, s)| (plain(n), portable(&plain(s))))
        .collect::<Vec<_>>();
    let urls = files
        .urls
        .iter()
        .map(|(n, s)| (plain(n), portable(s)))
        .collect::<Vec<_>>();
    let entry_points = files
        .entry_points
        .iter()
        .map(|(n, s)| (plain(n), portable(&plain(s))))
        .collect::<Vec<_>>();
    let mut project_env = p.env.iter().collect::<Vec<_>>();
    project_env.sort_by(|a, b| compare_utf16(a.0, b.0));
    let mut allowed = VARIABLES
        .iter()
        .filter_map(|&k| Some((k, vars.get(OsStr::new(k))?.to_string_lossy().into_owned())))
        .collect::<Vec<_>>();
    allowed.sort();
    let encoded = array![
        portable(&text(&python.real_path)),
        &python.version,
        &python.implementation,
        &python.cache_tag,
        files.cfg.as_deref().map(portable),
        entries,
        pth,
        urls,
        entry_points,
        config.map(|c| text(c.path.strip_prefix(root).unwrap_or(&c.path))),
        config.map(|c| &c.text),
        p.python.as_deref(),
        &p.args,
        project_env,
        allowed
    ];
    sha256_text(&to_string(&encoded))
}
fn portable_path(s: &str, root: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for (i, _) in s.match_indices(root) {
        let end = i + root.len();
        if s[end..]
            .chars()
            .next()
            .is_none_or(|c| matches!(c, '/' | '"' | '\'') || is_js_whitespace(c))
        {
            out.push_str(&s[at..i]);
            out.push_str("<worktree>");
            at = end;
        }
    }
    out.push_str(&s[at..]);
    out
}
fn finder(stem: &str) -> String {
    format!("__editable___{stem}_finder").replace(|c: char| !c.is_ascii_alphanumeric(), "_")
}
fn unversioned(stems: &[(&str, &str)], s: &str) -> String {
    let mut s = s.to_owned();
    for (stem, name) in stems {
        if s == format!("{stem}.dist-info") {
            return format!("{name}.dist-info");
        }
        s = s
            .replace(
                &format!("__editable__.{stem}."),
                &format!("__editable__.{name}."),
            )
            .replace(&finder(stem), &finder(name));
    }
    s
}

fn file_url(url: &str) -> Option<PathBuf> {
    let mut data = url.strip_prefix("file:")?;
    if let Some(tail) = data.strip_prefix("//") {
        data = tail.strip_prefix("localhost").unwrap_or(tail);
    }
    if !data.starts_with('/') {
        return None;
    }
    let mut bytes = vec![];
    let mut input = data.split(['?', '#']).next()?.bytes();
    while let Some(c) = input.next() {
        bytes.push(if c == b'%' {
            let pair = [input.next()?, input.next()?];
            u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?
        } else {
            c
        });
    }
    Some(resolve(Path::new("/"), String::from_utf8(bytes).ok()?))
}

pub(super) fn editables<'a>(root: &Path, files: &'a Files) -> io::Result<Vec<(&'a str, &'a str)>> {
    let mut stems = vec![];
    for (name, data) in &files.urls {
        let Ok(url) = parse(data) else { continue };
        if url["dir_info"]["editable"].as_bool() != Some(true) {
            continue;
        }
        let Some(dir) = url["url"].as_str().and_then(file_url) else {
            continue;
        };
        let dir = real(&dir);
        if !dir.starts_with(real(root)) {
            // Errors or missing evidence cannot establish the exception. Only
            // in-tree editables have their versions removed from the key.
            if let Some(site) = &files.site
                && super::stage::empty(site, name, &dir).unwrap_or(false)
            {
                continue;
            }
            return Err(io::Error::other(format!(
                "{name} editable outside worktree: {}. Run uv sync or the project's install.",
                dir.display()
            )));
        }
        if let Some(stem) = name.strip_suffix(".dist-info")
            && let Some((dist, _)) = stem.split_once('-')
        {
            stems.push((stem, dist));
        }
    }
    Ok(stems)
}
