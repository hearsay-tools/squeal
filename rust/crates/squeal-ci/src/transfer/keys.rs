//! A proof and a local key share one commit. Only `.git` comes from
//! outside the commit, and it contributes its kind, never its contents.
use super::*;
use squeal_keys::{
    check_key::{TestFile, encode_segment, key_from_segments},
    files::{ABSENT_LISTING, GitEntry, git_entry_hash as kind_hash, names_hash},
};
use std::{cell::OnceCell, path::Path};

pub use squeal_keys::files::GIT_ENTRY_PATH as GIT_ENTRY;
type Blobs = HashMap<String, String>;

pub fn git_entry_hash(root: &Path) -> Option<String> {
    let entry = root.join(GIT_ENTRY).metadata().ok()?;
    kind_hash(Some(if entry.is_dir() {
        GitEntry::Directory
    } else {
        GitEntry::File
    }))
}

pub struct Rekeying<'a> {
    pub worktree_id: &'a str,
    pub root: &'a Path,
    /// A missing commit refuses every re-key, unlike an empty tree.
    pub blobs: Option<&'a Blobs>,
    /// Policy `inputs` for the stored-list fallback.
    pub inputs: Option<&'a Value>,
    /// When supplied, only this worktree's own lists are admissible.
    pub closures: Option<&'a HashMap<TestFileRef, Vec<String>>>,
}
impl<'a> Rekeying<'a> {
    pub fn new(worktree_id: &'a str, root: &'a Path, blobs: Option<&'a Blobs>) -> Self {
        Self {
            worktree_id,
            root,
            blobs,
            inputs: None,
            closures: None,
        }
    }
}
#[derive(Debug, Clone)]
pub enum RekeyOutcome {
    Rekeyed {
        key: String,
        environment: String,
        closure: Vec<String>,
        observed: Value,
    },
    Refused {
        refused: &'static str,
        list: Option<Vec<String>>,
    },
}
impl RekeyOutcome {
    fn refused(reason: &'static str) -> Self {
        Self::Refused {
            refused: reason,
            list: None,
        }
    }
}

struct Commit<'a> {
    blobs: &'a Blobs,
    listings: OnceCell<Blobs>,
    git: Option<String>,
}
fn git_entry_at(blobs: &Blobs, git: Option<String>) -> Commit<'_> {
    Commit {
        blobs,
        listings: OnceCell::new(),
        git,
    }
}
impl Commit<'_> {
    fn listings(&self) -> Blobs {
        let mut names = HashMap::<&str, HashSet<&str>>::new();
        for p in self
            .blobs
            .keys()
            .filter(|p| !p.ends_with('/') && p.as_str() != GIT_ENTRY)
        {
            let mut child = p.as_str();
            loop {
                let (dir, name) = child.rsplit_once('/').unwrap_or(("", child));
                if !names.entry(dir).or_default().insert(name) || dir.is_empty() {
                    break;
                }
                child = dir;
            }
        }
        names
            .into_iter()
            .map(|(dir, set)| {
                let path = if dir.is_empty() {
                    "./".into()
                } else {
                    format!("{dir}/")
                };
                (path, names_hash(&set.into_iter().collect::<Vec<_>>()))
            })
            .collect()
    }
    fn segment(&self, path: &str, git: Option<&str>) -> String {
        let hash = if path == GIT_ENTRY {
            git
        } else if path.ends_with('/') {
            Some(
                self.listings
                    .get_or_init(|| self.listings())
                    .get(path)
                    .map_or(ABSENT_LISTING, String::as_str),
            )
        } else {
            self.blobs.get(path).map(String::as_str)
        };
        encode_segment(path, hash)
    }
    fn key(&self, f: &Value, env: &str, paths: &[String], git: Option<&str>) -> String {
        let file = TestFile {
            project: text(&f["project"]),
            path: text(&f["path"]),
        };
        let parts = &f["keyParts"];
        let segments = paths
            .iter()
            .map(|p| self.segment(p, git))
            .collect::<Vec<_>>();
        key_from_segments(
            env,
            file,
            &segments,
            text(&parts["dependencies"]),
            text(&parts["runtime"]),
        )
    }
    fn proven(&self, f: &Value, env: &str) -> bool {
        let Some(list) = f["closure"]["paths"].as_array() else {
            return false;
        };
        let paths = strings(&f["closure"]["paths"]);
        if list.len() != paths.len() {
            return false;
        }
        let matches = |git: Option<&str>| f["key"] == self.key(f, env, &paths, git).as_str();
        matches(None)
            || (paths.iter().any(|p| p == GIT_ENTRY)
                && [GitEntry::File, GitEntry::Directory]
                    .into_iter()
                    .any(|kind| matches(kind_hash(Some(kind)).as_deref())))
    }
}

/// The key calculation for `at-keys-ci` once the caller has checked the
/// source, environment and observed rows. Do not settle unproven keys.
pub fn at_keys_ci(
    root: &Path,
    blobs: &Blobs,
    file: &Value,
    exported: &str,
    local: &str,
) -> Option<String> {
    let at = git_entry_at(blobs, git_entry_hash(root));
    at.proven(file, exported).then(|| {
        at.key(
            file,
            local,
            &strings(&file["closure"]["paths"]),
            at.git.as_deref(),
        )
    })
}

/// Call after adding missing closure and observation rows. Only the local
/// list can grow; an exported input cannot disappear even if absent at HEAD.
pub fn rekey_files(
    store: &ScratchStore,
    bundle: &Value,
    here: &Rekeying<'_>,
) -> Result<HashMap<TestFileRef, RekeyOutcome>> {
    rekey_in(store.connection(), bundle, here)
}
pub(super) fn rekey_in(
    db: &Connection,
    bundle: &Value,
    here: &Rekeying<'_>,
) -> Result<HashMap<TestFileRef, RekeyOutcome>> {
    prove(db, bundle, here, &mut lists::Shared::default())
}
pub(super) fn prove(
    db: &Connection,
    bundle: &Value,
    here: &Rekeying<'_>,
    shared: &mut lists::Shared,
) -> Result<HashMap<TestFileRef, RekeyOutcome>> {
    let files = items(&bundle["testFiles"]);
    let Some(blobs) = here.blobs else {
        return Ok(files
            .iter()
            .map(|f| (id(f), RekeyOutcome::refused("commit")))
            .collect());
    };
    let at = git_entry_at(blobs, git_entry_hash(here.root));
    let declared = lists::Declared::new(here)?;
    let local = environment::local(db, here.worktree_id)?;
    let mut envs = HashMap::new();
    for e in items(&bundle["environments"]) {
        let hash = local
            .iter()
            .find(|l| l["project"] == e["project"] && environment::compatible(e, l))
            .map(|l| text(&l["hash"]));
        envs.insert(text(&e["project"]), (text(&e["hash"]), hash));
    }
    let mut outcome = |file: &TestFileRef, f: &Value| -> Result<RekeyOutcome> {
        let Some((env, local)) = envs.get(file.project.as_str()) else {
            return Ok(RekeyOutcome::refused("unproven"));
        };
        if !at.proven(f, env) {
            return Ok(RekeyOutcome::refused("unproven"));
        }
        let Some(hash) = local else {
            return Ok(RekeyOutcome::refused("environment"));
        };
        let observed = shared.observed(db, file)?;
        let Some(closure) = declared.closure(db, here, file, &observed)? else {
            return Ok(RekeyOutcome::refused("unlisted"));
        };
        let held = closure.iter().collect::<HashSet<_>>();
        if strings(&f["closure"]["paths"])
            .iter()
            .any(|p| !held.contains(p))
        {
            return Ok(RekeyOutcome::Refused {
                refused: "list",
                list: Some(closure),
            });
        }
        Ok(RekeyOutcome::Rekeyed {
            key: at.key(f, hash, &closure, at.git.as_deref()),
            environment: (*hash).into(),
            closure,
            observed,
        })
    };
    let mut out = HashMap::new();
    for f in files {
        let file = id(f);
        let result = outcome(&file, f)?;
        out.insert(file, result);
    }
    Ok(out)
}
