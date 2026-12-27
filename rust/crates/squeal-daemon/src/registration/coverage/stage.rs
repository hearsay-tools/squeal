//! The runner removes its reports directory on close. Take custody before
//! acknowledging its results. Never give the Worker a runner-supplied path.
use super::*;
use rustix::fs::{AtFlags, Dir, Mode, OFlags, open, openat, renameat, unlinkat};
use squeal_store::repos::TestFileRef;
use std::{
    collections::HashSet,
    fs::File,
    os::{fd::OwnedFd, unix::fs::MetadataExt},
};

const READ: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK);

pub(super) struct Stage(pub Temp);
impl Drop for Stage {
    fn drop(&mut self) {
        if let Err(e) = self.0.cleanup() {
            eprintln!("coverage cleanup: {e}");
        }
    }
}

fn invalid() -> io::Error {
    io::Error::other("invalid coverage payload")
}
fn regular(dir: &OwnedFd, name: &str) -> io::Result<()> {
    let fd = File::from(openat(dir, name, READ, Mode::empty())?);
    let m = fd.metadata()?;
    if !m.is_file() || m.nlink() != 1 || m.len() > 64 << 20 {
        return Err(invalid());
    }
    Ok(())
}

/// The folders below the temporary one, the file, and the name of the folder
/// for its children. None is a place where no runner writes a payload.
fn place<'a>(rel: &'a str, logs: &'a Path) -> Option<(Vec<&'a str>, &'a str, String)> {
    let mut parts: Vec<_> = rel.split('/').collect();
    if parts.iter().any(|p| matches!(*p, "" | "." | "..")) {
        return None;
    }
    let name = parts.pop()?;
    let stem = name.strip_suffix(".json")?;
    if let [instance, ".tmp"] = *parts {
        let token = stem.strip_prefix("coverage-")?;
        let hex = |c: u8| c.is_ascii_hexdigit() || c == b'-';
        let own = instance.starts_with("coverage-") && !token.is_empty() && token.bytes().all(hex);
        return own.then(|| (parts, name, format!("children-{token}")));
    }
    // node:test and Jest write into the folder of their run. They know it by
    // an alias, a link that is not followed here.
    let run = logs.file_name()?.to_str()?;
    let known = match parts[..] {
        [_, "node-test", _, cov] => cov.starts_with("cov-") && stem.starts_with("coverage-"),
        [_, "jest", _, "cov", _] => true,
        _ => false,
    };
    if !known || parts[0].strip_prefix(".writer-") != Some(run) {
        return None;
    }
    parts[0] = run;
    Some((parts, name, "children".into()))
}

impl Stage {
    fn claim(&self, env: &WorktreeEnv, logs: &Path, file: &Value, id: usize) -> io::Result<Value> {
        let payload = Path::new(file["payload"].as_str().ok_or_else(invalid)?);
        let rel = payload
            .strip_prefix(env.temp())
            .map_err(|_| invalid())?
            .to_str()
            .ok_or_else(invalid)?;
        let (folders, name, children_name) = place(rel, logs).ok_or_else(invalid)?;
        let dir = READ | OFlags::DIRECTORY;
        let mut from = open(env.temp(), dir, Mode::empty())?;
        for folder in folders {
            from = openat(from, folder, dir, Mode::empty())?;
        }
        let to = open(&self.0.path, dir, Mode::empty())?;
        // renameat does not follow a link. Check the *moved* object before
        // allowing any consumer to read it, including every child payload.
        let dest = format!("payload-{id}");
        renameat(&from, name, &to, &dest)?;
        regular(&to, &dest)?;
        let mut job = object! {"testFile"=>file["testFile"].clone(),"payload"=>self.0.path.join(dest).to_str().unwrap()};
        // node:test names the root that its scripts are read from. Never another.
        if let Some(own) = file.get("ownRoot") {
            if own.as_str() != env.root().to_str() {
                return Err(invalid());
            }
            if let Value::Object(o) = &mut job {
                o.insert("ownRoot", own.clone());
            }
        }
        if let Some(children) = file.get("children") {
            let name = children_name;
            if children["root"].as_str() != env.root().to_str()
                || children["dir"].as_str() != payload.with_file_name(&name).to_str()
            {
                return Err(invalid());
            }
            let target = format!("children-{id}");
            match renameat(&from, &name, &to, &target) {
                Err(rustix::io::Errno::NOENT) => return Ok(job),
                result => result?,
            }
            let child = openat(&to, &target, dir, Mode::empty())?;
            for (i, entry) in Dir::read_from(&child)?.enumerate() {
                let entry = entry?;
                let name = entry.file_name().to_str().map_err(|_| invalid())?;
                if matches!(name, "." | "..") {
                    continue;
                }
                if i >= 1024 {
                    return Err(invalid());
                }
                regular(&child, name)?;
            }
            if let Value::Object(o) = &mut job {
                o.insert("children",object!{"root"=>children["root"].clone(),"dir"=>self.0.path.join(target).to_str().unwrap()});
            }
        }
        Ok(job)
    }
    pub fn file(&self, name: &str) -> io::Result<File> {
        let dir = open(&self.0.path, READ | OFlags::DIRECTORY, Mode::empty())?;
        let fd = openat(
            &dir,
            name,
            OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::RDWR | OFlags::NOFOLLOW,
            Mode::RUSR | Mode::WUSR,
        )?;
        unlinkat(&dir, name, AtFlags::empty())?;
        Ok(File::from(fd))
    }
}

impl Batch {
    pub fn stage(engine: &WorktreeEngine, run: LocalCoverage) -> io::Result<Self> {
        let (env, format) = engine.analysis_environment();
        let exclude = engine
            .status_view()
            .policy()
            .policy
            .get("coverage")
            .unwrap()["exclude"]
            .clone();
        let stage = Stage(Temp::create(env.temp())?);
        let pending = engine.pending_run().unwrap();
        let logs = pending.log_dir;
        let selected: HashSet<_> = pending.batch.files.iter().map(|f| &f.file).collect();
        let mut keys = vec![];
        let mut jobs = vec![];
        let mut seen = HashSet::new();
        let mut dropped = 0;
        let mut index = 0;
        for (w, wire) in run.wires.iter().enumerate() {
            for (f, file) in wire["files"]
                .as_array()
                .ok_or_else(invalid)?
                .iter()
                .enumerate()
            {
                index += 1;
                let Some(test) = TestFileRef::from_json(&file["testFile"]) else {
                    dropped += 1;
                    continue;
                };
                // Only a dispatched producer may surrender a payload, even
                // for cleanup after a cut. Never move a foreign file.
                if !selected.contains(&test) {
                    dropped += 1;
                    continue;
                }
                let claimed = stage.claim(&env, logs, file, index);
                let Some(key) = run.keys.get(&test) else {
                    dropped += 1;
                    continue;
                };
                if !seen.insert(test) {
                    return Err(io::Error::other("duplicate coverage producer"));
                }
                match claimed {
                    Ok(job) => {
                        keys.push(key.clone());
                        jobs.push(object! {"wire"=>w as i64,"file"=>f as i64,"job"=>job});
                    }
                    Err(e) => {
                        eprintln!("coverage payload: {e}");
                        dropped += 1;
                    }
                }
            }
        }
        Ok(Self {
            stage,
            at: pending.batch.at,
            env,
            format,
            exclude,
            wires: run.wires,
            jobs,
            keys,
            dropped,
            alone: false,
            hurries: engine.pending_hurries(),
        })
    }
}
