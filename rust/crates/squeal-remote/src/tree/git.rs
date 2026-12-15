//! Read Git names as bytes until an exact match; only well-formed UTF-8
//! names can appear in the manifest. Never use a replacement character alias.
use super::process::{command, pump, run};
use crate::tree_wire::{TreeEntry, inside_root, tree_blob};
use squeal_json::JsString;
use squeal_worktree::WorktreeEnv;
use std::{
    collections::{HashMap, HashSet},
    io,
};

pub const PATHSPEC_LIMIT: (usize, usize) = (100, 16 * 1024);

pub fn tree_pathspecs(paths: &[JsString]) -> Option<Vec<String>> {
    let mut specs = vec![];
    let mut seen = HashSet::new();
    let mut size = 0;
    for name in paths.iter().filter_map(JsString::as_str) {
        if !inside_root(name) || !seen.insert(name) {
            continue;
        }
        let spec = format!(":(literal){name}");
        size += spec.len() + 1;
        if specs.len() == PATHSPEC_LIMIT.0 || size > PATHSPEC_LIMIT.1 {
            return None;
        }
        specs.push(spec);
    }
    Some(specs)
}
fn listed(env: &WorktreeEnv, specs: Option<&[String]>) -> io::Result<Vec<u8>> {
    let mut args = vec![
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
    ];
    if let Some(specs) = specs {
        args.push("--");
        args.extend(specs.iter().map(String::as_str));
    }
    run(env, &args, &[])
}
fn nul(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes.split(|&b| b == 0)
}

pub fn tree_paths(env: &WorktreeEnv) -> io::Result<Vec<JsString>> {
    let bytes = listed(env, None)?;
    let mut paths: Vec<_> = nul(&bytes)
        .filter(|p| inside_root(p))
        .filter_map(|p| std::str::from_utf8(p).ok().map(JsString::from))
        .collect();
    paths.sort_unstable();
    paths.dedup();
    Ok(paths)
}

/// Unique members in request order, whether Git saw a narrow or whole-tree query.
pub fn tree_paths_for(env: &WorktreeEnv, paths: &[JsString]) -> io::Result<Vec<JsString>> {
    let specs = tree_pathspecs(paths);
    if specs.as_ref().is_some_and(Vec::is_empty) {
        return Ok(vec![]);
    }
    let bytes = listed(env, specs.as_deref())?;
    Ok(tree_members(paths, &bytes))
}

/// Match exact bytes from a NUL-delimited listing. Invalid UTF-16 queries
/// cannot name files; invalid UTF-8 output cannot name other files.
pub fn tree_members(paths: &[JsString], listing: &[u8]) -> Vec<JsString> {
    let mut names: HashSet<_> = nul(listing).collect();
    paths
        .iter()
        .filter(|p| {
            p.as_str()
                .is_some_and(|p| inside_root(p) && names.remove(p.as_bytes()))
        })
        .cloned()
        .collect()
}

pub(super) struct Candidate {
    pub oid: JsString,
    pub link: bool,
}
pub(super) fn clean_index(env: &WorktreeEnv) -> io::Result<HashMap<Vec<u8>, Candidate>> {
    let config = run(env, &["config", "--get", "core.autocrlf"], &[])?;
    let staged = run(env, &["ls-files", "--stage", "-v", "-z"], &[])?;
    let status = run(
        env,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=no",
            "--ignore-submodules=all",
            "--no-renames",
        ],
        &[],
    )?;
    let mut clean = HashMap::new();
    if matches!(
        config.trim_ascii().to_ascii_lowercase().as_slice(),
        b"true" | b"input" | b"yes" | b"on" | b"1"
    ) {
        return Ok(clean);
    }
    let dirty: HashSet<_> = nul(&status).filter_map(|s| s.get(3..)).collect();
    let mut input = vec![];
    for line in nul(&staged) {
        let Some(tab) = line.iter().position(|&b| b == b'\t') else {
            continue;
        };
        let path = &line[tab + 1..];
        if !inside_root(path) || dirty.contains(path) || std::str::from_utf8(path).is_err() {
            continue;
        }
        let Ok(head) = std::str::from_utf8(&line[..tab]) else {
            continue;
        };
        let mut fields = head.split(' ');
        let (Some("H"), Some(mode @ ("100644" | "100755" | "120000")), Some(oid), Some("0")) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        clean.insert(
            path.to_owned(),
            Candidate {
                oid: oid.into(),
                link: mode == "120000",
            },
        );
        input.extend_from_slice(path);
        input.push(0);
    }
    if !input.is_empty() {
        let attrs = run(
            env,
            &[
                "check-attr",
                "-z",
                "--stdin",
                "eol",
                "text",
                "crlf",
                "filter",
                "ident",
                "working-tree-encoding",
            ],
            &input,
        )?;
        let mut fields = nul(&attrs);
        // Empty attribute values are fields too. Dropping one shifts all later triples.
        while let (Some(path), Some(_), Some(value)) = (fields.next(), fields.next(), fields.next())
        {
            if value != b"unspecified" {
                clean.remove(path);
            }
        }
    }
    Ok(clean)
}

/// The batch is an optimization. A missing object, a bad digest, a failed
/// writer or a broken Git leaves the corresponding path for the wire write.
pub fn materialize_from_git<E>(
    env: &WorktreeEnv,
    entries: &[TreeEntry],
    mut write: impl FnMut(&TreeEntry, &[u8]) -> Result<(), E>,
) -> HashSet<JsString> {
    let mut done = HashSet::new();
    let dir = env.root().join(".git");
    if entries.is_empty() || !dir.exists() {
        return done;
    }
    let mut by_blob: HashMap<&str, Vec<_>> = HashMap::new();
    let mut input = Vec::new();
    for entry in entries {
        let Some(sha) = entry.blob.as_str() else {
            continue;
        };
        if sha.len() != 40
            || !sha
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            continue;
        }
        by_blob
            .entry(sha)
            .or_insert_with(|| {
                input.extend_from_slice(sha.as_bytes());
                input.push(b'\n');
                vec![]
            })
            .push(entry);
    }
    if input.is_empty() {
        return done;
    }
    let Ok(mut cmd) = command(env) else {
        return done;
    };
    cmd.arg("--git-dir").arg(dir).args(["cat-file", "--batch"]);
    let mut buf = vec![];
    let _ = pump(&mut cmd, &input, |chunk| {
        buf.extend_from_slice(chunk);
        let mut rest = buf.as_slice();
        while let Some(n) = rest.iter().position(|&b| b == b'\n') {
            let invalid = || io::Error::other("invalid cat-file header");
            let mut fields = std::str::from_utf8(&rest[..n])
                .map_err(|_| invalid())?
                .split(' ');
            let sha = fields.next().unwrap();
            let kind = fields.next().ok_or_else(invalid)?;
            let body = &rest[n + 1..];
            if kind == "missing" {
                rest = body;
                continue;
            }
            let size = fields
                .next()
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or_else(invalid)?;
            if body.len() <= size {
                break;
            }
            if body[size] != b'\n' {
                return Err(invalid());
            }
            let bytes = &body[..size];
            rest = &body[size + 1..];
            if kind == "blob"
                && let Some(targets) = by_blob.get(sha)
                && tree_blob(bytes) == sha
            {
                for entry in targets {
                    if write(entry, bytes).is_ok() {
                        done.insert(entry.path.clone());
                    }
                }
            }
        }
        buf.drain(..buf.len() - rest.len());
        Ok(())
    });
    done
}
