//! previous.json stores byte-exact originals and fingerprints. The shell's
//! installed file also tracks trees, config edits and non-native installs.
use super::{Change, Node, Node::*, Paths, Result, pending::length, settings};
use squeal_json::{Value, object, parse, to_string};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

// Older user-bin launchers name a literal path, sometimes with spaces.
// Never search a larger script for this command or ignore trailing arguments.
fn literal(word: &str) -> Option<&Path> {
    let path = match word.chars().next()? {
        q @ ('\'' | '"') => word[1..].strip_suffix(q)?,
        _ if !word.contains(char::is_whitespace) => word,
        _ => return None,
    };
    (!path.starts_with('-')
        && path
            .chars()
            .all(|c| c.is_alphanumeric() || " ./_-+".contains(c)))
    .then(|| Path::new(path))
}

fn launcher_line(line: &str) -> bool {
    let command = line.strip_prefix("exec ").unwrap_or(line);
    let Some((program, args)) = command.split_once(' ') else {
        return false;
    };
    let args = args.strip_suffix(r#" "$@""#).unwrap_or(args);
    let path = args
        .strip_prefix("--disable-warning=ExperimentalWarning ")
        .unwrap_or(args);
    literal(program).is_some_and(|p| p.ends_with("node"))
        && literal(path).is_some_and(|p| p.ends_with("dist/cli/squeal.mjs"))
}

const DIRECT: &str = r#"exec node --disable-warning=ExperimentalWarning "$(dirname "$0")/../dist/cli/squeal.mjs" "$@""#;
const SPLIT: &str = r#"exec node --disable-warning=ExperimentalWarning "$(dirname "$0")/../dist/cli/$cli.mjs" "$@""#;
// Spec 025 (9a8504f0a4): pin every command, excluding plugin-specific comments.
const SPEC_025: &str = "e7b31a80ea1ea0a6a58f601b222f75dc631665368494c8e0bba08b6f73fa700d";

fn wrapper(text: &str) -> bool {
    let mut lines = text.lines();
    let Some(first) = lines.next() else {
        return false;
    };
    if first != "#!/bin/sh" {
        return lines.next().is_none() && launcher_line(first);
    }
    let commands: Vec<_> = lines
        .filter(|line| {
            let line = line.trim_start_matches([' ', '\t']);
            !line.is_empty() && !line.starts_with('#')
        })
        .collect();
    if commands.last().copied() != text.lines().next_back() {
        return false;
    }
    match commands.as_slice() {
        [line] => *line == DIRECT || launcher_line(line),
        ["cli=squeal", r#"[ "${1-}" = ps ] && cli=ps"#, rest @ ..] => {
            rest == [SPLIT] || super::digest(commands.join("\n").as_bytes()) == SPEC_025
        }
        _ => false,
    }
}

const HEAD: usize = 16 * 1024;
const TAIL: usize = 4 * 1024;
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
    let marker = match lines.next() {
        Some("#!/bin/sh") => lines.next(),
        first => first,
    };
    marker.is_some_and(|line| {
        line.strip_prefix("# squeal-launcher format ")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))
    }) || (bytes.len() <= 8 * 1024 && wrapper(text))
}

pub(super) fn recognized(path: &Path, node: &Node) -> bool {
    match node {
        File(bytes, _) => script(bytes),
        Link(_) => path.is_file() && sample(path).is_ok_and(|bytes| script(&bytes)),
        Missing => false,
    }
}

// Pair the rollback value with the live snapshot it was computed from.
pub(super) type Originals = BTreeMap<PathBuf, (Node, Node)>;

pub(super) fn record(originals: Originals, changes: &[Change], version: &str) -> Result<Node> {
    // As install.sh, which could not read more in one text (032-1229).
    let size = originals.values().map(|(o, _)| length(o)).sum::<usize>();
    if size > 360 << 20 {
        let versions = originals.keys().find_map(|path| {
            let dir = path.to_str()?.strip_suffix("/dist/runtime.mjs")?;
            Path::new(dir).parent()
        });
        let hint = versions.map_or_else(String::new, |dir| format!(" Close Codex, delete the folders of the oldest versions in {} and try again. Only a Codex conversation that began with one of them must then be started anew.", dir.display()));
        let size = size.div_ceil(1 << 20);
        return Err(format!("the old files that a rollback needs take {size} MB, and Squeal can keep 360 MB. No installed files were changed.{hint}").into());
    }
    let mut records = vec![];
    for (path, (value, now)) in originals {
        let installed = match changes.iter().find(|c| c.path == path) {
            Some(c) => c.after.fingerprint(),
            None => now.fingerprint(),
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

// Any commit in the marketplace makes Codex install its plugin again, over our
// files (032-987), and stable's runtime renews and prunes its own data folder.
// A file there that equals the original we saved holds nothing of the user's.
// A folder that is gone needs no original back. Anything else was edited.
// Mirrors install.sh.
fn in_plugin(path: &Path) -> bool {
    path.to_str().is_some_and(|p| {
        p.contains("/plugins/cache/hearsay/squeal/") || p.contains("/plugins/data/squeal-hearsay/")
    })
}

pub(super) fn removed(path: &Path) -> bool {
    in_plugin(path) && path.parent().is_some_and(|dir| !dir.exists())
}

fn reinstalled(path: &Path, original: &Node, now: &Node) -> bool {
    in_plugin(path) && matches!((original, now), (File(a, _), File(b, _)) if a == b)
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
    paths: &Paths,
    previous: &Node,
    owned: &Node,
    current: &Path,
    active: bool,
) -> Result<Originals> {
    let mut originals = Originals::new();
    if !active {
        return Ok(originals);
    }
    let mut edits = BTreeMap::new();
    for json in text(owned)?
        .lines()
        .filter_map(|line| line.strip_prefix("native "))
    {
        let entry = parse(json)?;
        if entry.get("edits").is_some() {
            edits.insert(path(&entry)?, entry);
        }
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
            if removed(&path) {
                continue;
            }
            let now = Node::read(&path)?;
            let original = Node::decode(entry.get("original").ok_or("missing original")?)?;
            let original = if entry["installed"] == now.fingerprint().as_str()
                || reinstalled(&path, &original, &now)
            {
                original
            } else {
                settings::undo(paths, &path, &now, &original, edits.get(&path))
                    .map_err(|e| format!("{}: {e}", path.display()))?
                    .ok_or_else(|| {
                        format!(
                            "{} changed since installation; refusing overwrite",
                            path.display()
                        )
                    })?
            };
            originals.insert(path, (original, now));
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
        if path != current && !originals.contains_key(&path) && !removed(&path) {
            let now = Node::read(&path)?;
            let original = snapshot(entry.get("original").ok_or("missing original")?)?;
            verify(
                &path,
                now == snapshot(value)? || reinstalled(&path, &original, &now),
            )?;
            originals.insert(path, (original, now));
        }
    }
    // Before previous.json the shell stored just the edits.
    for (path, record) in edits {
        if let std::collections::btree_map::Entry::Vacant(slot) = originals.entry(path) {
            let path = slot.key();
            let now = Node::read(path)?;
            let original = settings::undo(paths, path, &now, &Missing, Some(&record))
                .map_err(|e| format!("{}: {e}", path.display()))?
                .ok_or("invalid settings record")?;
            slot.insert((original, now));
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

/// `restored` paths hold their original again and are no longer ours.
pub(super) fn sync(
    owned: &Node,
    changes: &[Change],
    restored: &BTreeSet<PathBuf>,
    rollback: bool,
) -> Result<Option<Node>> {
    let input = text(owned)?;
    let mut output = String::new();
    for line in input.split_inclusive('\n') {
        let Some(json) = line.strip_prefix("native ") else {
            output.push_str(line);
            continue;
        };
        let entry = parse(json)?;
        let path = path(&entry)?;
        if entry.get("value").is_some() && (removed(&path) || restored.contains(&path)) {
            continue;
        }
        let Some(change) = changes.iter().find(|c| c.path == path) else {
            output.push_str(line);
            continue;
        };
        if let Some(value) = entry.get("value") {
            let original = snapshot(&entry["original"])?;
            verify(
                &path,
                snapshot(value)? == change.before || reinstalled(&path, &original, &change.before),
            )?;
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
