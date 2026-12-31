//! Keep the bytes by digest. An import id also binds the receiver's environment;
//! `import_rekeys`, not the id alone, says which worktree already used them.
use super::*;
use crate::primitives::lower_hex;
use squeal_ci::{
    codec::read_bundle_limited,
    endpoints::blobs_of,
    transfer::{self, Rekeying, Upload},
};
use squeal_json::{array, object, parse, to_string};
use squeal_keys::{
    digest::{sha256_hex, sha256_text},
    environment::KEY_FORMAT_VERSION,
};
use squeal_store::repos::TestFileRef;
use std::{collections::HashSet, fs};

// Over three times the largest observed export (137,034,938 bytes).
const UNPACKED_LIMIT: usize = 512 * 1024 * 1024;

// The store needs the original SQLite code to distinguish damage from contention.
fn sql(e: Box<dyn std::error::Error>) -> rusqlite::Error {
    match e.downcast::<rusqlite::Error>() {
        Ok(error) => *error,
        Err(other) => rusqlite::Error::ToSqlConversionFailure(bad(other).into()),
    }
}
fn bad(e: impl ToString) -> io::Error {
    io::Error::other(e.to_string())
}
fn file(f: &Value) -> TestFileRef {
    TestFileRef::new(
        f["project"].as_str().unwrap_or_default(),
        f["path"].as_str().unwrap_or_default(),
    )
}

#[cfg(test)]
mod lineage;

// Upload never writes a worktree's keys, known_states, runs or witnesses.
// A placement skips held result keys and completion only inserts missing
// import headers. New candidates still need lookup and normal acceptance.
// Most takes begin without a new name. If they said otherwise, each open
// worktree would lose the steps by which it follows the lists, and would have
// to read every list again (032-1268).
fn admission(upload: &Upload, maps: &transfer::Maps) -> fn() -> writer::Effect {
    if upload.grows(maps) {
        || writer::Effect::Import { observations: true }
    } else {
        placement
    }
}
fn placement() -> writer::Effect {
    writer::Effect::Import {
        observations: false,
    }
}

impl Work<'_> {
    fn identity(&self, hash: &str) -> io::Result<String> {
        let pairs = self.read(|tx| {
            let mut env = tx.prepare(
                "SELECT project,hash FROM worktree_environment_hashes
                 WHERE worktree_id=? ORDER BY project",
            )?;
            env.query_map([&self.input.id], |r| {
                Ok(array![r.get::<_, String>(0)?, r.get::<_, String>(1)?])
            })?
            .collect::<rusqlite::Result<Vec<Value>>>()
        })?;
        Ok(sha256_text(&format!("{hash}\n{}", to_string(&pairs.into())))[..16].to_owned())
    }
    pub(super) fn held(&self) -> io::Result<HashMap<String, String>> {
        self.read(|tx| {
            let mut stmt = tx.prepare(
                "SELECT header,file_hash FROM imports
                 WHERE id NOT IN (SELECT id FROM import_identities) ORDER BY imported_at",
            )?;
            let mut rows = stmt.query([])?;
            let mut found = HashMap::new();
            while let Some(row) = rows.next()? {
                let hash = row.get::<_, String>(1)?;
                if lower_hex(&hash, 64)
                    && let Ok(h) = parse(&row.get::<_, String>(0)?)
                    && h["keyFormat"] == KEY_FORMAT_VERSION
                    && let Some(commit) = h["commit"].as_str()
                {
                    found.insert(commit.to_owned(), hash);
                }
            }
            Ok(found)
        })
    }
    fn served(&self, id: String) {
        *self.input.served.lock().unwrap() = Some((id, self.input.lists.clone()));
    }
    // A worktree with no proof takes the whole export. An existing one only
    // compares files whose lists have since moved (018-79). A content edit
    // alone does not affect a proof at the publication's commit.
    fn relisted(&self, id: &str, hash: &str) -> io::Result<Option<HashSet<TestFileRef>>> {
        self.read(|tx| {
            let mut stmt = tx.prepare(
                "SELECT project,path,list,refused FROM import_rekeys
                 WHERE worktree_id=? AND import_id=?",
            )?;
            for own in [id, &hash[..16]] {
                let mut rows = stmt.query([self.input.id.as_str(), own])?;
                let mut mine = false;
                let mut compared = HashMap::new();
                while let Some(row) = rows.next()? {
                    mine = true;
                    if row
                        .get::<_, Option<String>>(3)?
                        .is_some_and(|s| s != "list" && s != "unlisted")
                    {
                        continue;
                    }
                    let f = TestFileRef::new(row.get::<_, String>(0)?, row.get::<_, String>(1)?);
                    compared.insert(f, row.get::<_, String>(2)?);
                }
                if mine {
                    // Never start a new environment-specific id with a partial
                    // export when only the file-only CLI id had a comparison.
                    let lists = &self.input.lists;
                    let due = transfer::moved(tx, compared, |f| lists.paths(f)).map_err(sql)?;
                    return Ok((own == id || due.is_empty()).then_some(due));
                }
            }
            Ok(None)
        })
    }
    pub(super) fn reuse(&self, commit: &str, hash: &str) -> io::Result<bool> {
        let id = self.identity(hash)?;
        if self
            .input
            .served
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|(known, lists)| known == &id && lists.same(&self.input.lists))
        {
            return Ok(true);
        }
        let dir = self
            .ctx
            .scratch
            .database(StoreKind::Main)?
            .with_file_name("exports");
        let path = dir.join(hash);
        if dir.is_symlink() || path.is_symlink() || !path.is_file() {
            return Ok(false);
        }
        let bytes = fs::read(path)?;
        if sha256_hex(&[&bytes]) != hash {
            return Ok(false);
        }
        let due = self.relisted(&id, hash)?;
        if due.as_ref().is_some_and(HashSet::is_empty) {
            self.served(id);
        } else {
            self.take(commit, &bytes, false, due.as_ref())?;
        }
        Ok(true)
    }
    pub(super) fn clear(&self, nearer: &[&str]) -> io::Result<()> {
        let key = format!("shared-refused:{}", self.input.id);
        if let Some(text) = self.read(|tx| notes::read(tx, &key))?
            && let Ok(m) = parse(&text)
            && !nearer.contains(&m["commit"].as_str().unwrap_or_default())
        {
            self.write(notes::remote(&self.input.id, key, String::new()))?;
        }
        Ok(())
    }
    fn begin(&self, upload: &Arc<Upload>) -> io::Result<()> {
        for _ in 0..3 {
            let (protected, maps) = self.read(|tx| {
                let protected = upload.protected(tx)?;
                let maps = upload.prepare(tx, &protected).map_err(sql)?;
                Ok((protected, maps))
            })?;
            let touches = admission(upload, &maps);
            let begin = upload.clone();
            let job = Job::conditional("shared", Priority::Reconcile, move |tx| {
                let fresh = begin.begin(tx, &protected, &maps).map_err(sql)?;
                Ok(fresh.then_some(()))
            })
            .declared(touches)
            .signal_commit(&self.ctx.writer.stored().imports);
            // Interrupted means a proven rollback of our superseded plan
            // (or a stopped reader). Never replay an ambiguous write.
            match self.write(job) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted && !self.input.stopped() => (),
                result => return result,
            }
        }
        Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "observations changed during import; will try again",
        ))
    }
    pub(super) fn take(
        &self,
        commit: &str,
        bytes: &[u8],
        keep: bool,
        due: Option<&HashSet<TestFileRef>>,
    ) -> io::Result<()> {
        let bundle = read_bundle_limited(bytes, UNPACKED_LIMIT).map_err(bad)?;
        let h = &bundle["header"];
        if h["commit"] != commit {
            return Err(bad("the export commit differs from the ref"));
        }
        let root = &self.input.id;
        if h["keyFormat"] != KEY_FORMAT_VERSION {
            let m = object! {
                "ci" => object! {"version"=>h["squealVersion"].clone(),"keyFormat"=>h["keyFormat"].clone()},
                "here" => object! {"version"=>crate::VERSION,"keyFormat"=>KEY_FORMAT_VERSION},
                "commit" => commit,
                "at" => epoch()?,
            };
            self.write(notes::remote(
                root,
                format!("shared-refused:{root}"),
                to_string(&m),
            ))?;
        }
        transfer::validate_import(&bundle).map_err(bad)?;
        let bundle = match due {
            Some(files) => transfer::relisted(&bundle, files),
            None => bundle,
        };
        let mut table = squeal_engine::paths::PathTable::default();
        for startup in bundle["observedStartup"].as_array().unwrap() {
            for p in startup["paths"].as_array().unwrap() {
                table.intern(p.as_str().unwrap_or_default().as_bytes())?;
            }
        }
        let hash = sha256_hex(&[bytes]);
        let id = self.identity(&hash)?;
        let store = self.ctx.scratch.database(StoreKind::Main)?;
        if keep {
            transfer::keep(&store, &hash, bytes)?;
        }
        let blobs = self
            .git(&["ls-tree", "-r", "-z", "--full-tree", commit], 30)
            .and_then(|b| blobs_of(&b).ok());
        let upload = Arc::new(Upload::new(bundle, hash, id.clone(), epoch()?).map_err(bad)?);
        self.begin(&upload)?;
        let mut proofs = transfer::Proofs::default();
        let signal = &self.ctx.writer.stored().imports;
        for batch in upload.batches() {
            let mut here = Rekeying::new(root, self.input.env.root(), blobs.as_ref());
            let paths = batch["testFiles"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|row| {
                    let f = file(row);
                    self.input.lists.paths(&f).map(|paths| (f, paths))
                })
                .collect();
            here.closures = Some(&paths);
            let outcomes =
                self.read(|tx| Upload::prove(&mut proofs, tx, &batch, &here).map_err(sql))?;
            for (batch, outcomes) in Upload::writes(&batch, outcomes) {
                let part = upload.clone();
                let input = self.input;
                let id = input.id.clone();
                let env = input.env.clone();
                self.write(
                    Job::new("shared", Priority::Reconcile, move |tx| {
                        let here = Rekeying::new(&id, env.root(), None);
                        part.write(tx, &batch, &here, outcomes.clone()).map_err(sql)
                    })
                    .declared(placement),
                )?;
            }
        }
        let refusal = format!("shared-refused:{root}");
        self.write(
            Job::new("shared", Priority::Reconcile, move |tx| {
                upload.finish(tx).map_err(sql)?;
                notes::set(tx, &refusal, "")
            })
            .declared(placement)
            .signal_commit(signal),
        )?;
        self.served(id);
        Ok(())
    }
}

#[test]
fn a_busy_import_is_still_lock_contention() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let owner = rusqlite::Connection::open(&path).unwrap();
    owner.execute_batch("BEGIN IMMEDIATE").unwrap();
    let other = rusqlite::Connection::open(path).unwrap();
    other.busy_timeout(Duration::ZERO).unwrap();
    let error = other.execute_batch("BEGIN IMMEDIATE").unwrap_err();
    let boxed: Box<dyn std::error::Error> = Box::new(error);
    assert!(writer::busy(&io::Error::other(sql(boxed))));
}
