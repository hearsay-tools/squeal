//! 032-1127. Stable's SQLite permits. A local reservation avoids even opening
//! a busy permit of this clone. Never hold the map's mutex over a file call.
mod turn;
use super::{Owner, epoch};
use crate::{primitives::random_hex, scratch::Scratch};
use squeal_engine::assembly::GroupSlot;
use squeal_json::{Value, object, to_string};
use squeal_presence::host::{
    self, HostEnv,
    pool::{self, PoolDir},
};
use squeal_store::{StoreKind, repos::TestFileRef};
use std::{
    collections::HashMap,
    fs,
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

type Signal = Arc<AtomicBool>;
pub(super) type Local = Arc<Mutex<HashMap<PathBuf, Signal>>>;

struct Reservation(Local, PathBuf);
impl Drop for Reservation {
    fn drop(&mut self) {
        self.0.lock().unwrap().remove(&self.1);
    }
}

pub(super) struct Slots {
    local: Local,
    turns: turn::Turns,
    owner: pool::Owner,
    base: PathBuf,
    clone: Option<Scratch>,
    dir: Option<PathBuf>,
}

impl Slots {
    pub fn new(owner: &Owner, env: &HostEnv, user: bool) -> Self {
        Self {
            local: owner.pool.slots.clone(),
            turns: Default::default(),
            owner: pool::Owner {
                pid: std::process::id(),
                worktree_id: owner.id.clone(),
            },
            base: host::slow_slot_dir(env, host::uid()),
            clone: (!user).then(|| owner.pool.scratch.clone()),
            dir: None,
        }
    }

    fn dir(&mut self) -> io::Result<&Path> {
        if self.dir.is_none() {
            let mut dir = self.base.clone();
            if let Some(clone) = &self.clone {
                let id = if clone.is_live() {
                    let file = clone
                        .database(StoreKind::Main)?
                        .with_file_name("repository-id");
                    repository_id(&file)?
                } else {
                    // Development stores have a closed file list and must
                    // never write the live store or share the user's slots.
                    clone.clone_id().to_owned()
                };
                let key = &squeal_keys::digest::sha256_hex(&[id.as_bytes()])[..16];
                dir.push(format!("repo.{key}"));
            }
            self.dir = Some(dir);
        }
        Ok(self.dir.as_deref().unwrap())
    }

    pub fn take(&mut self, group: &str, cap: usize, files: &[TestFileRef]) -> GroupSlot {
        match self.acquire(group, cap, files) {
            Ok((held, _)) if !held.is_empty() => GroupSlot::Taken(held),
            Ok((_, reason)) => {
                let dir = self.dir.as_ref().unwrap().to_string_lossy();
                let activity = object! {"kind"=>"waiting","for"=>"slot","slot"=>reason,
                "slotAt"=>object!{"dir"=>dir.as_ref(),"permits"=>cap as i64}};
                GroupSlot::Waiting {
                    activity,
                    problem: None,
                }
            }
            Err(e) => GroupSlot::Waiting {
                activity: object! {"kind"=>"waiting","for"=>"slot"},
                problem: Some(format!(
                    "Cannot take the {group} group's slot in {}: {e}. The group waits.",
                    self.base.display()
                )),
            },
        }
    }

    fn acquire(
        &mut self,
        group: &str,
        cap: usize,
        files: &[TestFileRef],
    ) -> io::Result<(Vec<Box<dyn Send>>, &'static str)> {
        let name = host::permit_names(group).ok_or(io::ErrorKind::InvalidInput)?;
        let dir = self.dir()?.to_owned();
        let mut prepared = None;
        let mut held = Vec::<Box<dyn Send>>::new();
        let mut dbs = vec![];
        let signal = Signal::default();
        let mut reason = "held";
        for i in 0..cap {
            let file = name(i as f64);
            let path = dir.join(&file);
            {
                let mut local = self.local.lock().unwrap();
                if let Some(other) = local.get(&path) {
                    other.store(true, Ordering::Relaxed);
                    continue;
                }
                local.insert(path.clone(), signal.clone());
            }
            let reservation = Reservation(self.local.clone(), path);
            if prepared.is_none() {
                let uid = host::uid();
                PoolDir::prepare(&self.base, uid).map_err(io::Error::other)?;
                let checked = PoolDir::prepare(&dir, uid).map_err(io::Error::other)?;
                let defer = self.turns.yields(group, checked.path());
                prepared = Some(checked);
                match defer {
                    Ok(true) => {
                        reason = "turn";
                        break;
                    }
                    Err(e) => eprintln!("{group} slot waiters: {e}"),
                    _ => (),
                }
            }
            let path = prepared.as_ref().unwrap().path().join(file);
            let at = epoch()?;
            if let Some(db) =
                pool::take_permit(&path, &self.owner, &|| at).map_err(io::Error::other)?
            {
                dbs.push((db, reservation));
                if dbs.len() == files.len() {
                    break;
                }
            }
        }
        if let Some(dir) = prepared
            && let Err(e) = self.turns.record(
                group,
                dir.path(),
                &self.owner.worktree_id,
                (!dbs.is_empty()).then_some(signal),
            )
        {
            eprintln!("{group} slot handover: {e}");
        }
        if !dbs.is_empty() {
            let list = Value::Array(files[..dbs.len()].iter().map(|f| object!{
                "project"=>f.project.as_str(),"path"=>f.path.as_str(),"durationMs"=>Value::Null}).collect());
            let list = to_string(&list);
            for (db, reservation) in dbs {
                if let Err(e) = holding(&db, &list) {
                    eprintln!("{group} slot holding: {e}");
                }
                // Close SQLite before making this index available locally.
                held.push(Box::new((db, reservation)));
            }
        }
        Ok((held, reason))
    }
}

fn holding(db: &rusqlite::Connection, list: &str) -> rusqlite::Result<()> {
    let tx = db.unchecked_transaction()?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS holding(pid INTEGER NOT NULL,since INTEGER NOT NULL,files TEXT NOT NULL); DELETE FROM holding")?;
    tx.execute(
        "INSERT INTO holding(pid,since,files) SELECT pid,since,? FROM holder",
        [list],
    )?;
    tx.commit()
}

/// Stable `repositoryId`: the winner links a complete random id. Neither a
/// path nor a clone id is a substitute: another clone can reuse the path.
fn repository_id(path: &Path) -> io::Result<String> {
    if !path.try_exists()? {
        let draft = path.with_extension(random_hex()?);
        let mut out = fs::File::options()
            .write(true)
            .mode(0o600)
            .create_new(true)
            .open(&draft)?;
        let wrote = writeln!(out, "{}", random_hex()?).and_then(|_| fs::hard_link(&draft, path));
        fs::remove_file(draft)?;
        if let Err(e) = wrote
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e);
        }
    }
    let stat = fs::symlink_metadata(path)?;
    if !stat.is_file() || stat.nlink() != 1 || stat.len() > 1 << 20 {
        return Err(io::Error::other("invalid repository-id"));
    }
    let file = fs::File::options()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)?;
    let mut bytes = vec![];
    file.take((1 << 20) + 1).read_to_end(&mut bytes)?;
    if bytes.len() > 1 << 20 {
        return Err(io::Error::other("large repository-id"));
    }
    Ok(squeal_keys::js::js_trim(&String::from_utf8_lossy(&bytes)).to_owned())
}
