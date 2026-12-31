//! A switch names all its writes in pending.json before the first one. If it
//! was killed (032-987), the next one takes it back before anything reads the
//! files, or finishes it when `current` has moved already. A file that is in
//! neither state was changed since, and stays. Mirrors install.sh.
use super::{Change, Node, Node::*, Paths, Result, digest, history::removed};
use base64::{Engine, engine::general_purpose::STANDARD};
use squeal_json::{Value, object, parse, to_string};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

pub(super) const FILE: &str = "pending.json";
/// install.sh cannot hold hundreds of old Codex runtimes in one string
/// (032-1229). Above this size a record of schema 2 names files in this folder
/// beside it, by the hash of their base64 text.
const SAVED: &str = "pending";
const LARGE: usize = 32 * 1024 * 1024;

fn clean(saved: &Path) -> Result<()> {
    if saved.is_dir() {
        fs::remove_dir_all(saved)?;
    }
    Ok(())
}

pub(super) fn settle(native: &Path) -> Result<()> {
    fs::remove_file(native.join(FILE))?;
    clean(&native.join(SAVED))
}

/// `made` is the version folder that the switch publishes.
pub(super) fn write(native: &Path, changes: &[Change], made: Option<&Path>) -> Result<()> {
    let name = |path: &Path| Ok::<_, &str>(Value::from(path.to_str().ok_or("invalid path")?));
    let saved = native.join(SAVED);
    if !native.join(FILE).try_exists()? {
        clean(&saved)?;
    }
    let text = |node: &Node| match node {
        File(bytes, _) => bytes.len().div_ceil(3) * 4,
        _ => 0,
    };
    let size: usize = changes
        .iter()
        .map(|c| text(&c.before) + text(&c.after))
        .sum();
    let encode = |node: &Node| match node {
        File(bytes, mode) if size > LARGE && text(node) > 65536 => {
            let name = digest(STANDARD.encode(bytes).as_bytes());
            let file = saved.join(&name);
            if !file.try_exists()? {
                File(bytes.clone(), 0o600).replace(&file)?;
            }
            Ok::<_, Box<dyn std::error::Error>>(object! {"saved"=>name,"mode"=>i64::from(*mode)})
        }
        _ => Ok(node.encode()),
    };
    let mut list = vec![];
    for c in changes {
        list.push(
            object! {"path"=>name(&c.path)?,"before"=>encode(&c.before)?,"after"=>encode(&c.after)?},
        );
    }
    let schema = if size > LARGE { 2 } else { 1 };
    let made: Vec<Value> = made.map(name).transpose()?.into_iter().collect();
    let record = object! {"schemaVersion"=>schema,"pid"=>i64::from(std::process::id()),"changes"=>list,"made"=>made,"gone"=>Vec::<Value>::new()};
    File(to_string(&record).into_bytes(), 0o600).replace(&native.join(FILE))
}

/// Whether `pid` is still the process that wrote the record at `since`.
fn running(pid: i64, since: SystemTime) -> bool {
    if pid == i64::from(std::process::id()) {
        return false;
    }
    let out = std::process::Command::new("ps")
        .args(["-o", "stat=", "-o", "etime=", "-p", &pid.to_string()])
        .output();
    let text = out.map_or_else(
        |_| String::new(),
        |out| String::from_utf8_lossy(&out.stdout).into_owned(),
    );
    // Nothing reaps a killed process in a container without an init.
    if text.trim().starts_with('Z') {
        return false;
    }
    let started = || {
        let units = [1, 60, 3600, 86400];
        let time = text.split_whitespace().nth(1)?;
        let parts = time.rsplit(['-', ':']).zip(units);
        let seconds = parts.map(|(n, unit)| Some(n.parse::<u64>().ok()? * unit));
        SystemTime::now().checked_sub(Duration::from_secs(seconds.sum::<Option<u64>>()?))
    };
    // A small ps knows no -p. Linux names each process in /proc too.
    let exists = Path::new("/proc").join(pid.to_string()).exists() || !text.trim().is_empty();
    exists && started().is_none_or(|start| start <= since + Duration::from_secs(2))
}

/// The folders that a killed write leaves beside its file.
fn clear(dir: &Path) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with(".squeal-")
            && entry.file_type()?.is_dir()
        {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}

fn list<'a>(record: &'a Value, key: &str) -> Result<&'a [Value]> {
    Ok(record[key].as_array().ok_or("invalid pending record")?)
}

fn path(value: &Value) -> Result<PathBuf> {
    Ok(value.as_str().ok_or("invalid pending path")?.into())
}

fn node(value: Option<&Value>, saved: &Path) -> Result<Node> {
    let value = value.ok_or("missing node in the pending record")?;
    let Some(name) = value["saved"].as_str() else {
        return Node::decode(value);
    };
    let hash = name.len() == 64 && name.bytes().all(|b| b.is_ascii_hexdigit());
    let mode = value["mode"].as_i64().filter(|m| (0..=0o777).contains(m));
    match (
        hash.then(|| Node::read(&saved.join(name))).transpose()?,
        mode,
    ) {
        (Some(File(bytes, _)), Some(mode))
            if digest(STANDARD.encode(&bytes).as_bytes()) == name =>
        {
            Ok(File(bytes, mode as u32))
        }
        _ => Err(format!("missing or changed: {}", saved.join(name).display()).into()),
    }
}

impl Paths {
    /// Repairs an interrupted switch; false where there was none.
    pub fn recover(&self) -> Result<bool> {
        if !self.native.join(FILE).try_exists()? {
            return Ok(false);
        }
        let lock = fs::File::open(&self.native)?;
        lock.try_lock().map_err(|_| "another update in progress")?;
        self.recover_locked()
    }

    pub(super) fn recover_locked(&self) -> Result<bool> {
        let file = self.native.join(FILE);
        let File(bytes, _) = Node::read(&file)? else {
            return Ok(false);
        };
        let record = parse(std::str::from_utf8(&bytes)?)?;
        if record["schemaVersion"] != 1 && record["schemaVersion"] != 2 {
            return Err(format!("unknown state in {}", file.display()).into());
        }
        let pid = record["pid"].as_i64().unwrap_or(0);
        if running(pid, file.metadata()?.modified()?) {
            return Err(format!("another installation is in progress: process {pid}").into());
        }
        let saved = self.native.join(SAVED);
        let mut changes = vec![];
        for entry in list(&record, "changes")? {
            changes.push(Change {
                path: path(&entry["path"])?,
                before: node(entry.get("before"), &saved)?,
                after: node(entry.get("after"), &saved)?,
            });
        }
        let find = |name: &str| {
            let path = self.native.join(name);
            changes.iter().find(|c| c.path == path)
        };
        let is = |c: &Change, node: &Node| Node::read(&c.path).is_ok_and(|now| now == *node);
        let known = |c: Option<&Change>| c.is_none_or(|c| is(c, &c.before) || is(c, &c.after));
        let moved = find("current");
        let gone = !list(&record, "gone")?.is_empty();
        // Another installation has finished since when one record is not known.
        if known(moved) && known(find("previous.json")) {
            let finish = moved.map_or(gone, |c| is(c, &c.after));
            if finish && gone {
                return Err("run install.sh again to finish its rollback or uninstall".into());
            }
            if !finish {
                changes.reverse();
            }
            for c in &changes {
                let (from, to) = if finish {
                    (&c.before, &c.after)
                } else {
                    (&c.after, &c.before)
                };
                if removed(&c.path) {
                    continue;
                }
                clear(c.path.parent().ok_or("missing install parent")?)?;
                if is(c, from) {
                    to.replace(&c.path)?;
                }
            }
            if !finish {
                for dir in list(&record, "made")? {
                    self.unmake(&path(dir)?)?;
                }
            }
        } else {
            for dir in list(&record, "made")? {
                clear(path(dir)?.parent().ok_or("missing install parent")?)?;
            }
            changes.reverse();
            self.put_back(&changes)?;
        }
        settle(&self.native)?;
        Ok(true)
    }

    /// An older Squeal, which knows neither this file nor Codex's data folder,
    /// has moved on. What it recorded is its own. The rest there is ours.
    fn put_back(&self, changes: &[Change]) -> Result<()> {
        let mut kept = vec![];
        if let File(bytes, _) = Node::read(&self.native.join("previous.json"))? {
            for entry in list(&parse(std::str::from_utf8(&bytes)?)?, "originals")? {
                kept.push(path(&entry["path"])?);
            }
        }
        for c in changes {
            if removed(&c.path) {
                continue;
            }
            clear(c.path.parent().ok_or("missing install parent")?)?;
            let name = c.path.to_str().ok_or("invalid pending path")?;
            let ours = name.contains("/plugins/data/squeal-hearsay/") && !kept.contains(&c.path);
            if ours && Node::read(&c.path).is_ok_and(|now| now == c.after) {
                c.before.replace(&c.path)?;
            }
        }
        Ok(())
    }

    fn unmake(&self, dir: &Path) -> Result<()> {
        let parents = [
            self.native.join("versions"),
            self.data.join("pi"),
            self.data.join("opencode"),
        ];
        let Some(parent) = parents.iter().find(|p| dir.parent() == Some(p)) else {
            return Err(format!("unsafe install path {}", dir.display()).into());
        };
        clear(parent)?;
        if dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            fs::remove_dir_all(dir)?;
        }
        // Only an empty one: a folder of Pi or OpenCode means that it is installed.
        let _ = fs::remove_dir(parent);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn only_a_living_writer_holds_its_record() {
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        let pid = i64::from(child.id());
        let now = SystemTime::now();
        assert!(running(pid, now));
        // A later process with the same number.
        assert!(!running(pid, now - Duration::from_secs(30)));
        // Killed, and nothing has reaped it.
        child.kill().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert!(!running(pid, now));
        child.wait().unwrap();
        assert!(!running(pid, now));
    }
}
