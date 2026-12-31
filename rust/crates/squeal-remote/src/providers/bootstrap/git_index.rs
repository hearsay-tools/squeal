//! Stage deltas, including conflicts and intent-to-add. C-quoted paths keep
//! tabs, newlines and non-UTF8 names lossless on the line protocol.
use super::{SINGLE_THREAD_PACK, check, git};
use crate::provider::MachineResult;
use squeal_worktree::WorktreeEnv;
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

pub struct StagedIndex {
    pub lines: String,
    pub intent: String,
    pub pack: Option<PathBuf>,
}
fn intent_to_add(debug: &str) -> String {
    let mut intent = String::new();
    let mut path = None;
    for line in debug.lines() {
        let Some(name) = path else {
            path = Some(line);
            continue;
        };
        if let Some((_, flags)) = line.rsplit_once("flags: ") {
            if u32::from_str_radix(flags.trim(), 16).is_ok_and(|flags| flags & 0x20000000 != 0) {
                intent.push_str(name);
                intent.push('\n');
            }
            path = None;
        }
    }
    intent
}
fn pack(
    env: &WorktreeEnv,
    dir: &Path,
    blobs: &str,
    ms: u64,
    cancel: Option<&AtomicBool>,
) -> MachineResult<PathBuf> {
    let mut cmd = git::command(env)?;
    // Into a file, never hold a large staged blob in memory. Git gets no path:
    // it would write the pack in the repository and rename it, which fails when
    // `dir` is on another filesystem, as /run/user is (032-1294).
    cmd.args(SINGLE_THREAD_PACK)
        .args(["pack-objects", "--stdout", "-q"]);
    let path = dir.join("staged.pack");
    let file = File::create(&path)?;
    git::run_into(&mut cmd, file, blobs.as_bytes(), ms, cancel)?;
    Ok(path)
}
pub fn staged_index(
    env: &WorktreeEnv,
    dir: &Path,
    ms: u64,
    cancel: Option<&AtomicBool>,
) -> MachineResult<StagedIndex> {
    let staged = git::text(
        env,
        &["-c", "core.quotePath=true", "ls-files", "-s"],
        cancel,
    )?;
    let tree = git::text(
        env,
        &[
            "-c",
            "core.quotePath=true",
            "ls-tree",
            "-r",
            "--full-tree",
            "HEAD",
        ],
        cancel,
    )?;
    let empty = git::text(env, &["hash-object", "-t", "blob", "/dev/null"], cancel)?;
    let empty = empty.trim();
    let zero = "0".repeat(empty.len());
    let mut paths = Vec::new();
    let mut head = HashMap::new();
    let mut here = HashMap::<_, Vec<&str>>::new();
    for line in tree.lines() {
        let (info, path) = line.split_once('\t').ok_or("invalid git tree entry")?;
        let mut fields = info.split_whitespace();
        let mode = fields.next().ok_or("missing mode")?;
        let id = fields.nth(1).ok_or("missing object")?;
        paths.push(path);
        head.insert(path, format!("{mode} {id} 0\t{path}"));
    }
    for line in staged.lines() {
        let (_, path) = line.split_once('\t').ok_or("invalid git index entry")?;
        if !head.contains_key(path) && !here.contains_key(path) {
            paths.push(path);
        }
        here.entry(path).or_default().push(line);
    }
    let mut lines = String::new();
    let mut blobs = String::new();
    let mut seen = HashSet::new();
    for path in paths {
        let mine = here.get(path).map_or(&[][..], Vec::as_slice);
        if let [entry] = mine
            && head.get(path).is_some_and(|v| v == entry)
        {
            continue;
        }
        lines.push_str(&format!("0 {zero}\t{path}\n"));
        for entry in mine {
            lines.push_str(entry);
            lines.push('\n');
            let mut fields = entry.split_whitespace();
            let mode = fields.next().unwrap();
            let id = fields.next().ok_or("missing object")?;
            if mode != "160000" && id != empty && seen.insert(id) {
                blobs.push_str(id);
                blobs.push('\n');
            }
        }
    }
    check(cancel)?;
    let intent = if lines.is_empty() {
        String::new()
    } else {
        intent_to_add(&git::text(
            env,
            &["-c", "core.quotePath=true", "ls-files", "--debug"],
            cancel,
        )?)
    };
    let pack = if blobs.is_empty() {
        None
    } else {
        Some(pack(env, dir, &blobs, ms, cancel)?)
    };
    Ok(StagedIndex {
        lines,
        intent,
        pack,
    })
}
