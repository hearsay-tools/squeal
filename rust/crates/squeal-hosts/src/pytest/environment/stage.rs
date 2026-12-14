//! Spec 027 D3. An outside editable can be a container build stage, not a
//! source tree. Recheck on admission and on each fingerprint comparison:
//! neither RECORD nor the external directory belongs to the portable hash.
use super::resolve;
use std::{fs, io, path::Path};

pub(super) fn empty(site: &Path, dist: &str, dir: &Path) -> io::Result<bool> {
    if !fs::symlink_metadata(dir)?.is_dir() {
        return Ok(false);
    }
    for ancestor in dir.ancestors() {
        match fs::symlink_metadata(ancestor.join(".git")) {
            Ok(_) => return Ok(false),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
    }
    let record = fs::read_to_string(site.join(dist).join("RECORD"))?;
    for line in record.lines() {
        let path = line.split(',').next().unwrap().trim_matches('"');
        if path.ends_with(".pth") && !path.contains(['/', '\\']) && !empty_pth(site, path)? {
            return Ok(false);
        }
    }
    code_free(dir)
}

fn empty_pth(site: &Path, name: &str) -> io::Result<bool> {
    let data = fs::read_to_string(site.join(name))?;
    for line in data.lines().map(str::trim_end) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with("import ") || line.starts_with("import\t") {
            if !empty_finder(site, line)? {
                return Ok(false);
            }
        } else {
            let path = resolve(site, line);
            if !fs::symlink_metadata(&path)?.is_dir() || !code_free(&path.canonicalize()?)? {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn empty_finder(site: &Path, line: &str) -> io::Result<bool> {
    let Some((name, call)) = line
        .strip_prefix("import ")
        .and_then(|s| s.split_once("; "))
    else {
        return Ok(false);
    };
    let stem = name
        .strip_prefix("__editable___")
        .and_then(|s| s.strip_suffix("_finder"));
    if !stem
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
        || call != format!("{name}.install()")
    {
        return Ok(false);
    }
    let source = fs::read_to_string(site.join(format!("{name}.py")))?;
    let empty = |key: &str| {
        source.lines().any(|line| {
            let Some((annotation, value)) = line.strip_prefix(key).and_then(|s| s.split_once('='))
            else {
                return false;
            };
            (annotation.trim().is_empty() || annotation.trim_start().starts_with(':'))
                && value.trim() == "{}"
        })
    };
    Ok(empty("MAPPING") && empty("NAMESPACES"))
}

fn code_free(dir: &Path) -> io::Result<bool> {
    let mut pending = vec![dir.to_owned()];
    let mut seen = 0;
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir)? {
            seen += 1;
            if seen > 10_000 {
                return Ok(false);
            }
            let entry = entry?;
            let kind = entry.file_type()?;
            let name = entry.file_name();
            if kind.is_dir() {
                if name != ".venv" && name != "__pypackages__" {
                    pending.push(entry.path());
                }
            } else if !kind.is_file()
                || [".py", ".pyc", ".pyd", ".so"]
                    .iter()
                    .any(|ext| name.as_encoded_bytes().ends_with(ext.as_bytes()))
            {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
