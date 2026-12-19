//! The CLI owns only its token. Re-read inside each short IMMEDIATE transaction
//! so concurrent wrappers, daemon placement and `start` cannot be overwritten.
use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension, TransactionBehavior};
use squeal_json::{Value, object, parse, to_string};
use squeal_presence::host::{pid_namespace, read_proc_stat};
use squeal_ps::model::lock_holders::{describe_holders, holders_from};
use squeal_store::layout::{StorePaths, resolve_common_dir};
use std::{
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    time::Duration,
};

pub(super) struct Store {
    pub path: PathBuf,
    key: String,
}

fn identity(pid: u32) -> Option<Value> {
    let ns = pid_namespace()?;
    let stat = read_proc_stat(&pid.to_string()).ok()??;
    Some(object! {"pid"=>pid as i64,"startTime"=> stat.start_time as i64,"pidNamespace"=>ns})
}

fn entries(raw: Option<String>) -> Vec<Value> {
    raw.and_then(|s| parse(&s).ok())
        .filter(|row| row["v"] == 1)
        .and_then(|row| row["entries"].as_array().cloned())
        .unwrap_or_default()
}

impl Store {
    // Failure to open means no hold (never migrate or recover here). Once
    // admitted, however, a rejected or busy write must prevent execution.
    pub fn existing(root: &Path, id: &str) -> Result<Self, String> {
        use squeal_store::{ReadOptions, StoreError, StoreKind, read_with};
        let missing = "no Squeal daemon has run in this worktree";
        let common = resolve_common_dir(root)
            .map_err(|e| e.to_string())?
            .ok_or(missing)?;
        let paths = StorePaths::of(&common);
        let path = paths.store;
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Err(missing.into());
        }
        if !paths.dir.symlink_metadata().is_ok_and(|m| m.is_dir())
            || !path
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.nlink() == 1)
        {
            return Err("unsafe Squeal store path".into());
        }
        match read_with(&path, StoreKind::Main, ReadOptions::ONCE, |_| Ok(())) {
            Ok(()) | Err(StoreError::Busy { .. }) => (),
            Err(StoreError::Missing { .. }) => return Err(missing.into()),
            Err(error) => {
                let why = match error {
                    StoreError::Version { found, .. } if found > squeal_store::SCHEMA_VERSION => {
                        "newer-schema".to_owned()
                    }
                    StoreError::Sqlite { ref source, .. }
                        if matches!(
                            source.sqlite_error_code(),
                            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
                        ) =>
                    {
                        "corrupt".to_owned()
                    }
                    _ => error.to_string(),
                };
                return Err(format!("its Squeal store could not be opened ({why})"));
            }
        }
        Ok(Self {
            path,
            key: format!("command-hold:{id}"),
        })
    }

    fn write(&self, change: impl FnOnce(&mut Vec<Value>)) -> Result<bool, String> {
        self.transaction(change).map_err(|e| {
            if matches!(
                e.sqlite_error_code(),
                Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
            ) {
                let owners = squeal_ps::host_source()
                    .and_then(|s| holders_from(&*s, &self.path.to_string_lossy()));
                format!(
                    "the store is busy after 10.0 s, {}",
                    describe_holders(owners.as_deref()).to_string_lossy()
                )
            } else {
                format!("its Squeal store could not be written ({e})")
            }
        })
    }

    fn transaction(&self, change: impl FnOnce(&mut Vec<Value>)) -> rusqlite::Result<bool> {
        let mut db = Connection::open_with_flags(
            &self.path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        db.busy_timeout(Duration::from_secs(10))?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?
            != squeal_store::SCHEMA_VERSION
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let raw = tx
            .query_row("SELECT value FROM meta WHERE key=?", [&self.key], |r| {
                r.get(0)
            })
            .optional()?;
        let mut rows = entries(raw);
        let before = rows.clone();
        change(&mut rows);
        if before == rows {
            return Ok(false);
        }
        if rows.is_empty() {
            tx.execute("DELETE FROM meta WHERE key=?", [&self.key])?;
        } else {
            let value = to_string(&object! {"v"=>1,"entries"=>rows});
            tx.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
                [&self.key, &value],
            )?;
        }
        tx.commit()?;
        Ok(true)
    }

    pub fn begin(
        &self,
        token: &str,
        since: i64,
        until: i64,
        command: &str,
        local: bool,
    ) -> Result<(), String> {
        let mut entry = object! {"token"=>token,"since"=>since,"until"=>until,"command"=>command,"wrapper"=>identity(std::process::id()),"child"=>Value::Null};
        if local && let Value::Object(o) = &mut entry {
            o.insert("placement", "local");
        }
        self.write(|rows| rows.push(entry)).map(|_| ())
    }
    pub fn update(&self, token: &str, child: Option<u32>) -> Result<(), String> {
        let process = child.and_then(identity);
        self.write(|rows| {
            if let Some(Value::Object(o)) = rows.iter_mut().find(|e| e["token"] == token) {
                if child.is_some() {
                    o.insert("child", process);
                } else {
                    o.insert("placement", "local");
                    *o = o
                        .iter()
                        .filter(|(k, _)| **k != "remoteMachineId")
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                }
            }
        })
        .map(|_| ())
    }
    pub fn remove(&self, token: &str) -> Result<bool, String> {
        self.write(|rows| rows.retain(|e| e["token"] != token))
    }
}
