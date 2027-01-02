//! A switch names all its writes in pending.json before the first one. If it
//! was killed (032-987), the next one takes it back before anything reads the
//! files, or finishes it when `current` has moved already. A file that is in
//! neither state was changed since, and stays. Mirrors install.sh.
use super::{Change, Node, Node::*, Paths, Result, digest, history::removed, temp};
use base64::{Engine, engine::general_purpose::STANDARD};
use squeal_json::{Value, object, parse, to_string};
use std::{
    collections::BTreeSet,
    fs,
    io::{ErrorKind, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

pub(super) const FILE: &str = "pending.json";
/// install.sh cannot hold hundreds of old Codex runtimes in one string
/// (032-1229). Above this size a record of schema 2 names files that hold them,
/// by the hash of their base64 text, in a folder of this switch.
const LARGE: usize = 32 * 1024 * 1024;

/// For a person: an older Squeal only names the file.
const NOTE: &str = "A switch of Squeal was interrupted. Squeal 0.2.0-beta.261 and older do not know this record. A newer install.sh or squeal update finishes it.";

pub(super) struct Journal {
    record: PathBuf,
    /// The folder's id and its files.
    saved: Option<(String, BTreeSet<String>)>,
    /// What each write of the switch calls its folder. A record of beta.261 and
    /// older names none.
    temp: Option<String>,
}

impl Journal {
    /// Saves what does not go into the record itself. `changes` are all of the
    /// switch, and none has begun.
    pub(super) fn open(native: &Path, changes: &[Change]) -> Result<Self> {
        let record = native.join(FILE);
        let nodes = || changes.iter().flat_map(|c| [&c.before, &c.after]);
        let mut journal = Self {
            record,
            saved: None,
            temp: Some(temp().into()),
        };
        if nodes().map(length).sum::<usize>() <= LARGE {
            return Ok(journal);
        }
        let large = |node: &&Node| length(node) > 65536;
        let files: BTreeSet<_> = nodes().filter(large).map(name).collect();
        let id = format!("{} {:?}", std::process::id(), SystemTime::now());
        journal.saved = Some((digest(id.as_bytes())[..32].into(), files));
        // First a record that changes nothing: no kill leaves a folder without one.
        journal.write(&[], None)?;
        let folder = journal.folder().ok_or("missing journal")?;
        if let Err(e) = fs::DirBuilder::new().mode(0o700).create(&folder) {
            fs::remove_file(&journal.record)?;
            return Err(format!("{}: {e}", folder.display()).into());
        }
        let mut written = BTreeSet::new();
        for node in nodes().filter(large) {
            if let (File(bytes, _), true) = (node, written.insert(name(node))) {
                let mut new = fs::OpenOptions::new();
                let mut file = new
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(folder.join(name(node)))?;
                file.write_all(bytes)?;
            }
        }
        Ok(journal)
    }

    fn of(record: &Path, value: &Value) -> Result<Self> {
        let hex = |s: &str, n| s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit());
        let mut saved = None;
        if let Some(id) = value["saved"]["id"].as_str().filter(|id| hex(id, 32)) {
            let files = list(&value["saved"], "files")?.iter();
            let files = files.map(|f| Some(f.as_str().filter(|f| hex(f, 64))?.to_owned()));
            saved = files.collect::<Option<_>>().map(|files| (id.into(), files));
        }
        if value["schemaVersion"] != if saved.is_some() { 2 } else { 1 } {
            return Err(format!("unknown state in {}", record.display()).into());
        }
        let temp = value["temp"].as_str();
        let temp = temp.filter(|t| t.strip_prefix(".squeal-").is_some_and(|id| hex(id, 32)));
        Ok(Self {
            record: record.into(),
            saved,
            temp: temp.map(Into::into),
        })
    }

    /// The folder that a killed write leaves beside its file. Only by its name.
    fn clear(&self, dir: &Path) -> Result<()> {
        let left = self.temp.as_ref().map(|temp| dir.join(temp));
        match left.map(fs::remove_dir_all) {
            Some(Err(e)) if !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                Err(e.into())
            }
            _ => Ok(()),
        }
    }

    /// Older betas remove each folder with `.squeal-` in front.
    fn folder(&self) -> Option<PathBuf> {
        let (id, _) = self.saved.as_ref()?;
        Some(self.record.with_file_name(format!("squeal-journal-{id}")))
    }

    /// `made` is the version folder that the switch publishes.
    pub(super) fn write(&self, changes: &[Change], made: Option<&Path>) -> Result<()> {
        let path = |path: &Path| Ok::<_, &str>(Value::from(path.to_str().ok_or("invalid path")?));
        let encode = |node: &Node| match node {
            File(_, mode) if self.saved.is_some() && length(node) > 65536 => {
                object! {"saved"=>name(node),"mode"=>i64::from(*mode)}
            }
            _ => node.encode(),
        };
        let mut list = vec![];
        for c in changes {
            list.push(
                object! {"path"=>path(&c.path)?,"before"=>encode(&c.before),"after"=>encode(&c.after)},
            );
        }
        let made: Vec<Value> = made.map(path).transpose()?.into_iter().collect();
        let mut record = object! {"schemaVersion"=>1,"pid"=>i64::from(std::process::id()),"changes"=>list,"made"=>made,"gone"=>Vec::<Value>::new()};
        if let (Some(temp), Value::Object(record)) = (&self.temp, &mut record) {
            record.insert("temp", temp.as_str());
        }
        if let (Some((id, files)), Value::Object(record)) = (&self.saved, &mut record) {
            let files: Vec<Value> = files.iter().map(|f| f.as_str().into()).collect();
            record.insert("schemaVersion", 2);
            record.insert("note", NOTE);
            record.insert("saved", object! {"id"=>id.as_str(),"files"=>files});
        }
        File(to_string(&record).into_bytes(), 0o600).replace(&self.record)
    }

    fn load(&self, value: Option<&Value>) -> Result<Node> {
        let value = value.ok_or("missing node in the pending record")?;
        let Some(hash) = value["saved"].as_str() else {
            return Node::decode(value);
        };
        let listed = self.saved.as_ref().filter(|(_, f)| f.contains(hash));
        let file = listed.and(self.folder()).ok_or("invalid pending node")?;
        let file = file.join(hash);
        let mode = value["mode"].as_i64().filter(|m| (0..=0o777).contains(m));
        match (Node::read(&file)?, mode) {
            (File(bytes, _), Some(mode)) => Ok(File(bytes, mode as u32)),
            _ => Err("missing"),
        }
        .ok()
        .filter(|node| name(node) == hash)
        .ok_or_else(|| format!("missing or changed: {}", file.display()).into())
    }

    /// Removes only what the record lists. Any other file stays, with the folder.
    /// A record without changes stays as it is: the disk can be full.
    pub(super) fn settle(&self, done: bool) -> Result<()> {
        if let (Some(folder), Some((_, files))) = (self.folder(), &self.saved) {
            if done {
                self.write(&[], None)?;
            }
            if folder.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                for file in files {
                    let file = folder.join(file);
                    if file.symlink_metadata().is_ok() {
                        fs::remove_file(file)?;
                    }
                }
                let _ = fs::remove_dir(folder);
            }
        }
        Ok(fs::remove_file(&self.record)?)
    }
}

/// How long the content is as the record's base64 text, and that text's hash.
pub(super) fn length(node: &Node) -> usize {
    match node {
        File(bytes, _) => bytes.len().div_ceil(3) * 4,
        _ => 0,
    }
}
fn name(node: &Node) -> String {
    match node {
        File(bytes, _) => digest(STANDARD.encode(bytes).as_bytes()),
        _ => String::new(),
    }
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

fn list<'a>(record: &'a Value, key: &str) -> Result<&'a [Value]> {
    Ok(record[key].as_array().ok_or("invalid pending record")?)
}

fn path(value: &Value) -> Result<PathBuf> {
    Ok(value.as_str().ok_or("invalid pending path")?.into())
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
        let journal = Journal::of(&file, &record)?;
        let pid = record["pid"].as_i64().unwrap_or(0);
        if running(pid, file.metadata()?.modified()?) {
            return Err(format!("another installation is in progress: process {pid}").into());
        }
        let mut changes = vec![];
        for entry in list(&record, "changes")? {
            changes.push(Change {
                path: path(&entry["path"])?,
                before: journal.load(entry.get("before"))?,
                after: journal.load(entry.get("after"))?,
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
                journal.clear(c.path.parent().ok_or("missing install parent")?)?;
                if is(c, from) {
                    to.replace(&c.path)?;
                }
            }
            if !finish {
                for dir in list(&record, "made")? {
                    self.unmake(&path(dir)?, &journal)?;
                }
            }
        } else {
            for dir in list(&record, "made")? {
                journal.clear(path(dir)?.parent().ok_or("missing install parent")?)?;
            }
            changes.reverse();
            self.put_back(&changes, &journal)?;
        }
        journal.settle(!changes.is_empty())?;
        Ok(true)
    }

    /// An older Squeal, which knows neither this file nor Codex's data folder,
    /// has moved on. What it recorded is its own. The rest there is ours.
    fn put_back(&self, changes: &[Change], journal: &Journal) -> Result<()> {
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
            journal.clear(c.path.parent().ok_or("missing install parent")?)?;
            let name = c.path.to_str().ok_or("invalid pending path")?;
            let ours = name.contains("/plugins/data/squeal-hearsay/") && !kept.contains(&c.path);
            if ours && Node::read(&c.path).is_ok_and(|now| now == c.after) {
                c.before.replace(&c.path)?;
            }
        }
        Ok(())
    }

    fn unmake(&self, dir: &Path, journal: &Journal) -> Result<()> {
        let parents = [
            self.native.join("versions"),
            self.native.join("rollback/0.1.812"),
            self.data.join("pi"),
            self.data.join("opencode"),
        ];
        let Some(parent) = parents.iter().find(|p| dir.parent() == Some(p)) else {
            return Err(format!("unsafe install path {}", dir.display()).into());
        };
        journal.clear(parent)?;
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
    fn a_large_journal_removes_only_its_own_files() {
        let temp = tempfile::tempdir().unwrap();
        let native = temp.path().canonicalize().unwrap();
        let change = |n: u8| Change {
            path: native.join(n.to_string()),
            before: File(vec![n; 20 << 20], 0o640),
            after: Missing,
        };
        let changes = [change(1), change(2)];
        let folders = || {
            let all = fs::read_dir(&native).unwrap().map(|e| e.unwrap().path());
            all.filter(|p| p.is_dir()).collect::<Vec<_>>()
        };
        for stranger in [false, true] {
            let journal = Journal::open(&native, &changes).unwrap();
            // The record is there, and changes nothing yet.
            let read = || parse(&fs::read_to_string(native.join(FILE)).unwrap()).unwrap();
            assert!(list(&read(), "changes").unwrap().is_empty());
            journal.write(&changes, None).unwrap();
            let again = Journal::of(&native.join(FILE), &read()).unwrap();
            let node = again.load(read()["changes"][1].get("before"));
            assert!(node.unwrap() == changes[1].before);
            let [folder] = &folders()[..] else { panic!() };
            assert_eq!(folder.read_dir().unwrap().count(), 2);
            if stranger {
                fs::write(folder.join("letter"), "mine").unwrap();
            }
            again.settle(true).unwrap();
            assert!(!native.join(FILE).exists());
            assert_eq!(folders().len(), usize::from(stranger));
            if stranger {
                assert_eq!(folder.read_dir().unwrap().count(), 1);
            }
        }
    }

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
