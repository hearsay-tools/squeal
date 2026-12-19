use super::Session;
use sha2::{Digest, Sha256};
use squeal_json::{Value, object, parse, to_string};
use squeal_ps::{
    ProcSource, PsSource,
    model::measure::{Sample, measure},
};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process,
    time::{Duration, Instant},
};

pub(super) struct Mark {
    id: String,
    path: PathBuf,
    worktree: String,
    text: String,
    since: i64,
}
impl Drop for Mark {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_file(&self.path)
            && e.kind() != io::ErrorKind::NotFound
        {
            eprintln!("squeal: could not clear exec permit mark: {e}");
        }
    }
}
impl Mark {
    pub fn new(dir: &Path, s: &Session<'_>, since: i64) -> Self {
        let digest = Sha256::digest(s.token.as_bytes());
        let id = format!("exec.{}", squeal_keys::digest::hex(&digest[..8]));
        Self {
            path: dir.join(format!("pool.mark.{id}")),
            id,
            worktree: s.id.clone(),
            text: s.text.clone(),
            since,
        }
    }
    pub fn publish(&self, index: Option<i64>, cores: f64) -> io::Result<()> {
        let body = object! {"v"=>1,"id"=>&self.id,"want"=>1,"grant"=>i64::from(index.is_some()),"since"=>index.is_none().then_some(self.since),"project"=>Value::Null,"cores"=>(cores*100.).round()/100.,"background"=>0,"kind"=>"exec","pid"=>process::id() as i64,"permitIndex"=>index,"worktreeId"=>&self.worktree,"command"=>&self.text};
        let mut file = tempfile::NamedTempFile::new_in(self.path.parent().unwrap())?;
        writeln!(file, "{}", to_string(&body))?;
        file.persist(&self.path)?;
        Ok(())
    }
    pub fn peers(&self, dir: &Path) -> io::Result<Peers> {
        let mut peers = Peers::default();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with("pool.mark.")
                || name.ends_with(".tmp")
                || !entry.file_type().is_ok_and(|t| t.is_file())
            {
                continue;
            }
            let Ok(modified) = entry.metadata().and_then(|m| m.modified()) else {
                continue;
            };
            if modified
                .elapsed()
                .is_ok_and(|age| age >= Duration::from_secs(30))
            {
                continue;
            }
            let Some(v) = fs::File::options()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(entry.path())
                .and_then(io::read_to_string)
                .ok()
                .and_then(|s| parse(&s).ok())
            else {
                continue;
            };
            let (Some(id), Some(want), Some(grant)) =
                (v["id"].as_str(), v["want"].as_i64(), v["grant"].as_i64())
            else {
                continue;
            };
            if id == self.id
                || want < 0
                || grant < 0
                || !matches!(v.get("since"), Some(Value::Null | Value::Int(_)))
            {
                continue;
            }
            if v["kind"] == "exec"
                && grant == 0
                && want > 0
                && v["since"]
                    .as_i64()
                    .is_some_and(|t| (t, id) < (self.since, &self.id))
            {
                peers.older = true;
            }
            let cores = match v["cores"] {
                Value::Int(n) if n >= 0 => n as f64,
                Value::Real(n) if n >= 0. => n,
                _ => grant as f64,
            };
            peers.cores += cores;
            if grant > 0 || cores > 0. {
                peers.marks.push(v);
            }
        }
        Ok(peers)
    }
}
#[derive(Default)]
pub(super) struct Peers {
    pub cores: f64,
    pub older: bool,
    marks: Vec<Value>,
}
impl Peers {
    pub fn blockers(&self, dir: &Path, count: i64) -> String {
        let mut lines = vec![];
        let mut grants = std::collections::HashMap::new();
        for v in &self.marks {
            let cores = v.get("cores").map(|c| format!("{c} cores"));
            if v["kind"] == "exec" {
                let index = v["permitIndex"]
                    .as_i64()
                    .map(|n| format!("permit {n}"))
                    .unwrap_or("waiting".into());
                let cpu = cores.map(|c| format!(", {c}")).unwrap_or_default();
                lines.push(format!(
                    "command `{}` (pid {}, {index}{cpu})",
                    v["command"].as_str().unwrap_or("?"),
                    v["pid"]
                ));
            } else {
                let id = v["id"].as_str().unwrap();
                grants.insert(id, v["grant"].as_i64().unwrap());
                let cpu = cores.map(|c| format!("{c}, ")).unwrap_or_default();
                lines.push(format!(
                    "daemon of worktree {id} ({cpu}{} permits)",
                    v["grant"]
                ));
            }
        }
        for i in 0..count {
            let name = format!("pool.{i}.lock");
            let path = dir.join(&name);
            if !path.symlink_metadata().is_ok_and(|m| m.is_file())
                || self
                    .marks
                    .iter()
                    .any(|v| v["permitIndex"].as_i64() == Some(i))
            {
                continue;
            }
            if matches!(super::take_probe(&path), Ok(true)) {
                continue;
            }
            let record = squeal_presence::host::read_record(&path);
            if let Some(wt) = record["worktreeId"].as_str() {
                if let Some(n) = grants.get_mut(wt)
                    && *n > 0
                {
                    *n -= 1;
                    continue;
                }
                lines.push(format!(
                    "{name} (pid {}, worktree {wt}, no fresh mark)",
                    record["pid"]
                ));
            } else {
                lines.push(format!("{name} (holder unknown)"));
            }
        }
        if lines.is_empty() {
            return "no marked holder".into();
        }
        lines.join(", ")
    }
}

#[derive(Default)]
pub(super) struct Tree {
    start: Option<Instant>,
    last: Option<Sample>,
}
impl Tree {
    pub fn read(&mut self) -> Option<f64> {
        let source = ProcSource::new(Path::new("/"));
        let pid = process::id();
        let mut todo = vec![pid];
        let mut seen = std::collections::HashSet::new();
        while let Some(p) = todo.pop() {
            if !seen.insert(p) {
                continue;
            }
            let Ok(tasks) = fs::read_dir(format!("/proc/{p}/task")) else {
                continue;
            };
            for t in tasks.flatten() {
                if let Ok(text) = fs::read_to_string(t.path().join("children")) {
                    todo.extend(
                        text.split_whitespace()
                            .filter_map(|s| s.parse::<u32>().ok()),
                    );
                }
            }
        }
        let pids = seen.into_iter().map(f64::from).collect::<Vec<_>>();
        let table = source.process_table(Some(&pids), None).ok()?;
        let at_ms = self
            .start
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs_f64()
            * 1000.;
        let pid = f64::from(pid);
        let last = std::mem::replace(
            &mut self.last,
            table.contains(pid).then_some(Sample {
                table,
                at_ms,
                host: None,
            }),
        )?;
        measure(&source, &last, self.last.as_ref()?, &[pid])
            .get(pid)?
            .cpu_pct
            .map(|v| v / 100.)
    }
}
