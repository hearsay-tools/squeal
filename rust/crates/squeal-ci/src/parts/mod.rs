//! `squeal-ci-part/3..6` part reader and writer (`src/core/ci/parts.ts`).
use squeal_json::{Value, parse, to_string};
use squeal_keys::js::sort_utf16;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
pub const PART_FORMAT: &str = "squeal-ci-part/6";
pub const PART_PREFIX: &str = "squeal-part-";
pub struct NamedPart {
    pub file: String,
    pub part: Value,
}

// Match process.cwd() even when an embedder supplies a symlinked TMPDIR.
pub(crate) fn physical_cwd(cwd: &Path) -> PathBuf {
    cwd.canonicalize().unwrap_or_else(|_| cwd.to_owned())
}

pub fn uuid() -> std::io::Result<String> {
    let mut b = [0u8; 16];
    fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    b[6] = (b[6] & 15) | 64;
    b[8] = (b[8] & 63) | 128;
    let mut s = squeal_keys::digest::hex(&b);
    for i in [20, 16, 12, 8] {
        s.insert(i, '-');
    }
    Ok(s)
}
pub fn write_part(dir: &Path, part: &Value) -> std::io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let file = dir.join(format!("{PART_PREFIX}{}.json", uuid()?));
    let mut out = fs::File::create_new(&file)?;
    writeln!(out, "{}", to_string(part))?;
    Ok(file)
}
fn paths(v: &Value) -> bool {
    v.as_array()
        .is_some_and(|a| a.iter().all(|p| p.as_str().is_some()))
}
fn validate(p: &Value) -> Result<(), String> {
    if p.as_object().is_none() {
        return Err("not a part".into());
    }
    let formats: Vec<_> = (3..=6).map(|i| format!("squeal-ci-part/{i}")).collect();
    if !formats.iter().any(|f| p["format"] == f.as_str()) {
        let actual = p
            .get("format")
            .map(to_string)
            .unwrap_or_else(|| "undefined".into());
        return Err(format!(
            "format {actual}, not {}",
            formats
                .iter()
                .map(|s| squeal_json::quote(s))
                .collect::<Vec<_>>()
                .join(" or ")
        ));
    }
    if p["header"].as_object().is_none()
        || p["projects"].as_array().is_none()
        || p["testFiles"].as_array().is_none()
    {
        return Err("a part without header, projects or testFiles".into());
    }
    if p["evidence"].as_object().is_none() {
        return Err("a part without evidence".into());
    }
    if p.get("stable").is_some_and(|s| {
        !s.as_object()
            .is_some_and(|o| o.iter().all(|(_, v)| v.is_null() || v.as_str().is_some()))
    }) {
        return Err("a part with a bad stable".into());
    }
    if p.get("unstable").is_some_and(|v| !paths(v)) {
        return Err("a part with a bad unstable".into());
    }
    if p.get("touched").is_some_and(|v| v != &"all" && !paths(v)) {
        return Err("a part with a bad touched".into());
    }
    Ok(())
}
pub fn read_part(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|e| {
        format!(
            "{}: not a JSON file ({})",
            path.display(),
            squeal_policy::node_error(&e, "open", path)
        )
    })?;
    let part = parse(&text).map_err(|e| {
        let reason = squeal_policy::json_parse_error(&text.encode_utf16().collect::<Vec<_>>())
            .map_or_else(|| e.to_string(), |s| s.to_string());
        format!("{}: not a JSON file ({reason})", path.display())
    })?;
    validate(&part).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(part)
}
pub fn read_parts_in(paths: &[PathBuf]) -> Result<Vec<NamedPart>, String> {
    let mut parts = vec![];
    for path in paths {
        let mut files = vec![];
        let error = |e: std::io::Error| {
            let why = squeal_policy::node_error(&e, "stat", path);
            format!(
                "cannot read {} ({})",
                path.display(),
                why.split(':').next().unwrap_or(&why)
            )
        };
        let kind = fs::metadata(path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                format!("no directory {}", path.display())
            } else {
                error(e)
            }
        })?;
        if kind.is_file() {
            files.push(path.clone());
        } else if kind.is_dir() {
            let mut names = vec![];

            for f in fs::read_dir(path).map_err(error)? {
                let name = f.map_err(error)?.file_name().to_string_lossy().into_owned();
                if name.starts_with(PART_PREFIX) && name.ends_with(".json") {
                    names.push(name);
                }
            }
            if names.is_empty() {
                return Err(format!(
                    "no part ({PART_PREFIX}*.json) in {}",
                    path.display()
                ));
            }
            sort_utf16(&mut names);
            files.extend(names.into_iter().map(|n| path.join(n)));
        } else {
            return Err(format!("no directory {}", path.display()));
        }
        for file in files {
            parts.push(NamedPart {
                file: file.display().to_string(),
                part: read_part(&file)?,
            });
        }
    }
    Ok(parts)
}
mod job;
pub(crate) use job::*;
