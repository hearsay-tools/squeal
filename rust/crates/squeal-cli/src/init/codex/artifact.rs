//! Decode the bounded, hash-checked gzip in memory. Do not construct any
//! paths on disk until every record and the complete inventory agree.
use super::{
    manifest::{self, PLUGIN_MANIFEST, RUNTIME_MANIFEST, RuntimeError as Error, is_number},
    publish::{set_mode, sha256},
    release::{exact, json},
};
use base64::{Engine, prelude::BASE64_STANDARD};
use squeal_json::Value;
use std::{collections::HashSet, fs, io::Write, path::Path};
use tempfile::TempDir;

const MAX_FILE: usize = 64 << 20;
const MAX_TOTAL: usize = 128 << 20;
const MAX_ENVELOPE: usize = 192 << 20;
const MAX_FILES: usize = 2048;

fn invalid(msg: impl Into<String>) -> Error {
    Error::new("runtime", msg.into())
}
fn large(msg: impl Into<String>) -> Error {
    Error::new("too-large", msg.into())
}
fn bad(msg: impl Into<String>) -> Error {
    Error::new("artifact", msg.into())
}

struct File {
    path: String,
    mode: i64,
    bytes: Vec<u8>,
}
fn safe(path: &str) -> bool {
    path.len() <= 1024
        && path.split('/').all(|s| {
            !matches!(s, "" | "." | "..")
                && s.len() <= 255
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._@+-".contains(&b))
        })
}
fn decode(record: &Value) -> Result<File, Error> {
    let path = record["path"]
        .as_str()
        .ok_or_else(|| bad("file without path"))?;
    if !safe(path) {
        return Err(invalid(format!("unsafe runtime path {path:?}")));
    }
    let mode = [0o644, 0o755]
        .into_iter()
        .find(|&m| is_number(&record["mode"], m))
        .ok_or_else(|| invalid(format!("invalid mode on {path}")))?;
    let data = record["data"]
        .as_str()
        .filter(|_| exact(record, 3))
        .ok_or_else(|| bad(format!("expected only path, mode and data for {path}")))?;
    if data.len() > MAX_FILE.div_ceil(3) * 4 {
        return Err(large(format!("file {path} too large")));
    }
    let bytes = BASE64_STANDARD
        .decode(data)
        .map_err(|_| bad(format!("invalid base64 for {path}")))?;
    if bytes.len() > MAX_FILE {
        return Err(large(format!("file {path} too large")));
    }
    Ok(File {
        path: path.to_owned(),
        mode,
        bytes,
    })
}
fn files(bytes: &[u8], version: &str) -> Result<Vec<File>, Error> {
    let envelope = squeal_ci::codec::gunzip_limited(bytes, MAX_ENVELOPE).map_err(|e| {
        if e == "gzip output exceeds limit" {
            large(e)
        } else {
            bad(e)
        }
    })?;
    let value = json(&envelope, "artifact")?;
    drop(envelope);
    if !exact(&value, 3) || !is_number(&value["schema"], 1) {
        return Err(bad("invalid artifact envelope"));
    }
    if value["version"] != version {
        return Err(invalid(format!("expected runtime {version}")));
    }
    let records = value["files"]
        .as_array()
        .ok_or_else(|| bad("expected files array"))?;
    if records.len() > MAX_FILES {
        return Err(large("too many runtime files"));
    }
    let mut files: Vec<File> = Vec::new();
    let mut paths = HashSet::new();
    let mut total = 0;
    for record in records {
        let file = decode(record)?;
        total += file.bytes.len();
        if total > MAX_TOTAL {
            return Err(large("runtime exceeds 128 MiB"));
        }
        if files.last().is_some_and(|last| last.path >= file.path) {
            return Err(bad("runtime paths must be unique and sorted"));
        }
        if !paths.insert(file.path.to_ascii_lowercase()) {
            return Err(invalid(format!("duplicate path {}", file.path)));
        }
        files.push(file);
    }
    for path in &paths {
        if path
            .match_indices('/')
            .any(|(i, _)| paths.contains(&path[..i]))
        {
            return Err(invalid(format!("{path} lies under another file")));
        }
    }
    Ok(files)
}
fn verify(files: &[File], version: &str, node: Option<&str>) -> Result<(), Error> {
    let text = files
        .iter()
        .find(|f| f.path == RUNTIME_MANIFEST && f.mode == 0o644)
        .and_then(|f| std::str::from_utf8(&f.bytes).ok())
        .ok_or_else(|| invalid("artifact has no 0644 runtime.json"))?;
    let manifest =
        manifest::parse_manifest(Path::new("artifact"), text).map_err(|e| invalid(e.message))?;
    if manifest.version != version || manifest.files.len() + 1 != files.len() {
        return Err(invalid(format!(
            "runtime.json does not describe the {version} artifact"
        )));
    }
    for file in files.iter().filter(|f| f.path != RUNTIME_MANIFEST) {
        if !manifest
            .entry(&file.path)
            .is_some_and(|(_, hash, mode)| *mode == file.mode && *hash == sha256(&file.bytes))
        {
            return Err(invalid(format!(
                "{} does not match runtime.json",
                file.path
            )));
        }
        if file.path == PLUGIN_MANIFEST {
            let plugin = json(&file.bytes, "runtime")?;
            if plugin["name"] != "squeal" || plugin["version"] != version {
                return Err(invalid(format!(
                    "{PLUGIN_MANIFEST} must name squeal at {version}"
                )));
            }
        }
    }
    if !node.is_some_and(|n| manifest::meets_floor(n, &manifest.node_floor)) {
        return Err(Error::new(
            "node",
            format!(
                "the runtime needs Node {} or newer; found {}",
                manifest.node_floor,
                node.unwrap_or("no Node on PATH")
            ),
        ));
    }
    Ok(())
}

pub(super) fn stage(
    bytes: &[u8],
    version: &str,
    node: Option<&str>,
    dir: &Path,
) -> Result<TempDir, Error> {
    let files = files(bytes, version)?;
    verify(&files, version, node)?;
    let err = |e: std::io::Error| Error::new("staging", format!("staging {}: {e}", dir.display()));
    fs::create_dir_all(dir).map_err(err)?;
    let tmp = tempfile::Builder::new()
        .prefix("squeal-runtime-")
        .tempdir_in(dir)
        .map_err(err)?;
    for file in files {
        let path = tmp.path().join(file.path);
        fs::create_dir_all(path.parent().unwrap()).map_err(err)?;
        fs::File::create_new(&path)
            .and_then(|mut f| f.write_all(&file.bytes))
            .and_then(|()| set_mode(&path, file.mode))
            .map_err(err)?;
    }
    Ok(tmp)
}
