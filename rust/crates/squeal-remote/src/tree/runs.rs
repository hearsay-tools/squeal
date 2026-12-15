//! Per-host log retention, spec 026 D8.1. Read regular files in recursive
//! readdir order (sorted siblings, then the next level), keeping their tails.
use super::{
    host::{HostError, TreeHost},
    lock::host_runs,
    sweep,
};
use crate::tree_wire::{LOG_BYTES, WireLog};
use squeal_json::JsString;
use squeal_keys::digest::base64;
use std::{
    collections::VecDeque,
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

impl TreeHost {
    pub fn run_dir(&mut self, run_id: &JsString) -> Result<PathBuf, HostError> {
        self.require_held()?;
        let mine = format!("{}-", std::process::id());
        let runs = self.state.join("runs");
        sweep::runs(&self.state, |name| {
            if name.starts_with(&mine) {
                self.running.contains(&runs.join(name))
            } else {
                host_runs(name)
            }
        })?;
        let mut name = mine;
        for u in run_id.units() {
            name.push(match char::from_u32(u.into()) {
                Some(c) if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') => c,
                _ => '_',
            });
        }
        let dir = runs.join(name);
        fs::create_dir_all(&dir)?;
        self.running.insert(dir.clone());
        Ok(dir)
    }
    pub fn logs(&mut self, dir: &Path) -> io::Result<Vec<WireLog>> {
        self.running.remove(dir);
        let mut dirs = VecDeque::from([dir.to_owned()]);
        let mut left = LOG_BYTES;
        let mut logs = vec![];
        while let Some(current) = dirs.pop_front() {
            let mut entries = fs::read_dir(current)?.collect::<io::Result<Vec<_>>>()?;
            entries.sort_by_key(|e| e.file_name());
            for entry in entries {
                let kind = entry.file_type()?;
                let path = entry.path();
                if kind.is_dir() {
                    dirs.push_back(path);
                    continue;
                }
                if !kind.is_file() || left == 0 {
                    continue;
                }
                let mut file = fs::File::open(&path)?;
                let start = file.metadata()?.len().saturating_sub(left as u64);
                file.seek(SeekFrom::Start(start))?;
                let mut bytes = vec![];
                file.take(left as u64).read_to_end(&mut bytes)?;
                left -= bytes.len();
                logs.push(WireLog {
                    name: path
                        .strip_prefix(dir)
                        .unwrap()
                        .to_string_lossy()
                        .as_ref()
                        .into(),
                    data: base64(&bytes).into(),
                });
            }
        }
        Ok(logs)
    }
}
