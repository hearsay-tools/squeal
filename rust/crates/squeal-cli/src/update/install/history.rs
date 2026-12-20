//! previous.json stores byte-exact originals and fingerprints. The shell's
//! installed file also tracks trees, config edits and non-native installs.
use super::{Change, Node, Node::*, Plan, Result};
use squeal_json::{Value, object, parse, to_string};
use std::{
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

// Only recognize the legacy Node invocation, not an arbitrary command
// with a Squeal path somewhere among its arguments.
fn launcher_line(line: &str) -> bool {
    if let Some(v) = line.strip_prefix("# squeal-launcher format ") {
        return !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit());
    }
    let line = line.trim_start();
    let command = line.strip_prefix("exec ").unwrap_or(line).trim_start();
    let Some((program, args)) = command.split_once(char::is_whitespace) else {
        return false;
    };
    if !Path::new(program.trim_matches(['\'', '"'])).ends_with("node") {
        return false;
    }
    let args = args.trim_start();
    let args = args
        .strip_prefix("--disable-warning=ExperimentalWarning ")
        .unwrap_or(args)
        .trim_start();
    let script = match args.chars().next() {
        Some(quote @ ('\'' | '"')) => args[1..]
            .split_once(quote)
            .filter(|(_, rest)| rest.is_empty() || rest.starts_with(char::is_whitespace))
            .map(|(s, _)| s),
        _ => args.split_whitespace().next(),
    };
    script.is_some_and(|s| !s.starts_with('-') && Path::new(s).ends_with("dist/cli/squeal.mjs"))
}

const HEAD: usize = 16 * 1024;
const TAIL: usize = 4 * 1024;
const PLUGIN_COMMAND: &str = r#"set -- node --disable-warning=ExperimentalWarning "$(dirname "$0")/../dist/cli/$cli.mjs" "$@""#;
const BUNDLE: &str = r#"#!/usr/bin/env node
import { createRequire as __squealCreateRequire } from "node:module";
const require = __squealCreateRequire(import.meta.url);
"#;

// A status check and a symlink target need only the two recognition windows.
// A regular file being replaced is instead sampled from its rollback snapshot.
pub(super) fn sample(path: &Path) -> io::Result<Vec<u8>> {
    let mut file = fs::File::open(path)?;
    let len = file.metadata()?.len();
    let mut bytes = vec![0; len.min(HEAD as u64) as usize];
    file.read_exact(&mut bytes)?;
    if len > HEAD as u64 {
        file.seek(SeekFrom::End(-(TAIL as i64)))?;
        bytes.resize(HEAD + TAIL, 0);
        file.read_exact(&mut bytes[HEAD..])?;
    }
    Ok(bytes)
}

fn cli_entrypoint(tail: &[u8]) -> bool {
    // The window can start mid-line, even mid-codepoint. Never match a suffix.
    let Some(start) = tail.iter().position(|&b| b == b'\n') else {
        return false;
    };
    let Ok(text) = std::str::from_utf8(&tail[start + 1..]) else {
        return false;
    };
    let mut lines = text.lines();
    lines.any(|line| line == "// src/cli/index.ts")
        && lines.any(|line| line == "process.exitCode = await main(process.argv.slice(2), {")
        && lines.next_back() == Some("});")
}

fn script(bytes: &[u8]) -> bool {
    let mut head = &bytes[..bytes.len().min(HEAD)];
    let tail = &bytes[bytes.len().saturating_sub(TAIL)..];
    if head.contains(&0) || tail.contains(&0) {
        return false;
    }
    // Ignore a partial final line (possibly cut inside a UTF-8 character).
    if bytes.len() > HEAD {
        let Some(end) = head.iter().rposition(|&b| b == b'\n') else {
            return false;
        };
        head = &head[..=end];
    }
    let Ok(text) = std::str::from_utf8(head) else {
        return false;
    };
    if text.starts_with(BUNDLE) {
        // ps.mjs shares the preamble. Only the CLI ends in the main invocation.
        return bytes.len() > HEAD && cli_entrypoint(tail);
    }
    let mut lines = text.lines();
    text.lines().any(launcher_line)
        || (bytes.len() <= 8 * 1024
            && lines.next() == Some("#!/bin/sh")
            && lines.any(|line| line == "cli=squeal")
            && lines.any(|line| line == r#"[ "${1-}" = ps ] && cli=ps"#)
            && lines.any(|line| line == PLUGIN_COMMAND)
            && lines.next_back() == Some(r#"exec "$@""#))
}

pub(super) fn recognized(path: &Path, node: &Node) -> bool {
    match node {
        File(bytes, _) => script(bytes),
        Link(_) => path.is_file() && sample(path).is_ok_and(|bytes| script(&bytes)),
        Missing => false,
    }
}

pub(super) fn record(originals: Plan, changes: &[Change], version: &str) -> Result<Node> {
    let mut records = vec![];
    for (path, value) in originals {
        let installed = match changes.iter().find(|c| c.path == path) {
            Some(c) => c.after.fingerprint(),
            None => Node::read(&path)?.fingerprint(),
        };
        records.push(object!{"path"=>path.to_str().ok_or("invalid install path")?,"original"=>value.encode(),"installed"=>installed});
    }
    let record = object! {"schemaVersion"=>1,"version"=>version,"originals"=>records};
    Ok(File(to_string(&record).into_bytes(), 0o600))
}

fn path(entry: &Value) -> Result<PathBuf> {
    Ok(PathBuf::from(
        entry["path"].as_str().ok_or("invalid rollback path")?,
    ))
}

fn text(owned: &Node) -> Result<&str> {
    match owned {
        Missing => Ok(""),
        File(bytes, _) => Ok(std::str::from_utf8(bytes)?),
        Link(_) => Err("unsafe installed state".into()),
    }
}

fn snapshot(value: &Value) -> Result<Node> {
    if let Some(target) = value["target"].as_str() {
        return Ok(Link(target.into()));
    }
    if let Some(data) = value["data"].as_str() {
        let mode = value["mode"]
            .as_i64()
            .filter(|n| (0..=0o777).contains(n))
            .ok_or("invalid installed mode")?;
        return Ok(File(data.as_bytes().to_vec(), mode as u32));
    }
    Node::decode(value)
}

fn verify(path: &Path, matches: bool) -> Result<()> {
    if !matches {
        return Err(format!(
            "{} changed since installation; refusing overwrite",
            path.display()
        )
        .into());
    }
    Ok(())
}

pub(super) fn originals(
    previous: &Node,
    owned: &Node,
    current: &Path,
    active: bool,
) -> Result<Plan> {
    let mut originals = Plan::new();
    if !active {
        return Ok(originals);
    }
    if let File(bytes, _) = previous {
        let record = parse(std::str::from_utf8(bytes)?)?;
        if record["schemaVersion"] != 1 {
            return Err("unknown rollback state".into());
        }
        for entry in record["originals"]
            .as_array()
            .ok_or("invalid rollback record")?
        {
            let path = path(entry)?;
            if path == current || originals.contains_key(&path) {
                return Err("invalid rollback path".into());
            }
            verify(
                &path,
                entry["installed"] == Node::read(&path)?.fingerprint().as_str(),
            )?;
            originals.insert(
                path,
                Node::decode(entry.get("original").ok_or("missing original")?)?,
            );
        }
    } else if previous != &Missing {
        return Err("unsafe rollback state".into());
    }
    // Legacy shell installs only wrote installed. Fill gaps, but never
    // replace an explicit original (including null) in previous.json.
    for json in text(owned)?
        .lines()
        .filter_map(|line| line.strip_prefix("native "))
    {
        let entry = parse(json)?;
        let Some(value) = entry.get("value") else {
            continue;
        };
        let path = path(&entry)?;
        if path != current && !originals.contains_key(&path) {
            verify(&path, Node::read(&path)? == snapshot(value)?)?;
            originals.insert(
                path,
                snapshot(entry.get("original").ok_or("missing original")?)?,
            );
        }
    }
    Ok(originals)
}

fn shell_value(node: &Node) -> Result<Value> {
    Ok(match node {
        Link(p) => object! {"target"=>p.to_str().ok_or("invalid link")?},
        File(b, m) => object! {"data"=>std::str::from_utf8(b)?,"mode"=>i64::from(*m)},
        Missing => Value::Null,
    })
}

pub(super) fn sync(owned: &Node, changes: &[Change], rollback: bool) -> Result<Option<Node>> {
    let input = text(owned)?;
    let mut output = String::new();
    for line in input.split_inclusive('\n') {
        let Some(json) = line.strip_prefix("native ") else {
            output.push_str(line);
            continue;
        };
        let entry = parse(json)?;
        let path = path(&entry)?;
        let Some(change) = changes.iter().find(|c| c.path == path) else {
            output.push_str(line);
            continue;
        };
        if let Some(value) = entry.get("value") {
            verify(&path, snapshot(value)? == change.before)?;
        }
        if rollback {
            continue;
        }
        if let Value::Object(mut obj) = entry
            && obj.get("value").is_some()
        {
            obj.insert("value", shell_value(&change.after)?);
            output.push_str(&format!("native {}\n", to_string(&Value::Object(obj))));
        } else {
            output.push_str(line);
        }
    }
    Ok(if output == input {
        None
    } else if output.is_empty() {
        Some(Missing)
    } else {
        Some(File(output.into_bytes(), 0o600))
    })
}
