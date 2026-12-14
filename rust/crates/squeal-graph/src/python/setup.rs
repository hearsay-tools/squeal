//! Translate declarative setuptools metadata into the same inputs as pyproject.
use super::project::{Table, Value};
use std::{fs, path::Path};

pub(super) fn supplement(dir: &Path, project: &mut Value) {
    let Ok(cfg) = fs::read_to_string(dir.join("setup.cfg")) else {
        return;
    };
    let mut section = String::new();
    let mut key = String::new();
    let mut name = None;
    let mut version = None;
    let mut dirs = Table::new();
    let mut packages = Vec::new();
    let mut find = Vec::new();
    for line in cfg.lines() {
        let s = line.trim();
        if s.is_empty() || s.starts_with(['#', ';']) {
            continue;
        }
        if let Some(header) = s.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = header.to_lowercase();
            key.clear();
            continue;
        }
        let val = if !line.starts_with(char::is_whitespace) || key.is_empty() {
            let Some((k, v)) = s.split_once(['=', ':']) else {
                continue;
            };
            key = k.trim().replace('-', "_").to_lowercase();
            v.trim()
        } else {
            s
        };
        let items = || {
            val.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| Value::Text(s.into()))
        };
        match (section.as_str(), key.as_str()) {
            ("metadata", "name") => name = Some(val),
            ("metadata", "version") => version = Some(val),
            ("options", "package_dir") => {
                if let Some((k, v)) = val.split_once('=') {
                    dirs.insert(k.trim().into(), Value::Text(v.trim().into()));
                }
            }
            ("options", "packages") if !val.ends_with(':') => packages.extend(items()),
            ("options.packages.find", "where") => find.extend(items()),
            _ => {}
        }
    }
    if name.is_none() && dirs.is_empty() && packages.is_empty() && find.is_empty() {
        return;
    }
    let mut put = |path: &str, value: Value| {
        let mut at = &mut *project;
        let mut keys = path.split('.').peekable();
        while let Some(k) = keys.next() {
            let (Value::Table(t) | Value::Inline(t)) = at else {
                return;
            };
            if keys.peek().is_none() {
                t.entry(k.into()).or_insert(value);
                return;
            }
            at = t.entry(k.into()).or_default();
        }
    };
    put(
        "project.name",
        Value::Text(name.unwrap_or("project").into()),
    );
    if let Some(version) = version {
        put("project.version", Value::Text(version.into()));
    }
    put(
        "build-system.build-backend",
        Value::Text("setuptools.build_meta".into()),
    );
    if !dirs.is_empty() {
        put("tool.setuptools.package-dir", Value::Table(dirs));
    }
    if !packages.is_empty() {
        put("tool.setuptools.packages", Value::List(packages));
    }
    if !find.is_empty() {
        put("tool.setuptools.packages.find.where", Value::List(find));
    }
}
