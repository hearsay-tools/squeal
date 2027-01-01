//! Additional SQL facts not covered by the test-news guard.
use super::{Evidence, Moved, Walks};
use crate::registration::evidence::File;
use crate::sql_budget::{BYTES, HOOKS_READ, WALK_HASH_BYTES, hash_text};
use rusqlite::{Error, Result, Row, Transaction};
use sha2::{Digest, Sha256};
use squeal_json::{JsString, Value, parse};
use squeal_store::repos::KEY_REVISION;

/// This worktree's own facts, and the walk of each file as last published.
pub(super) struct Mark {
    own: [u8; 32],
    /// None: the projection used no walk, so no list of a peer can change what
    /// it says. In a used store they are 74 MB (032-706).
    walks: Option<Vec<Walk>>,
}

enum Walk {
    /// Published under this worktree's key: its exact text.
    Trusted([u8; 32]),
    /// Published under another key, so it says nothing of this worktree.
    Foreign,
    /// Its publisher has no key now: an edit of the peer is not listed yet.
    Unkeyed([u8; 32]),
    Absent,
}

impl Mark {
    /// All that a projection may have used.
    pub(super) fn same(&self, now: &Self) -> bool {
        self.matches(now, |_, _| false)
    }

    /// For the news of a tool hook. A peer that lists a file under another key
    /// takes away a walk. It changes no key, result or claim of this worktree
    /// (032-571). A peer can also lose its key and get it back over one text.
    pub(super) fn same_but_foreign(&self, now: &Self) -> bool {
        self.matches(now, |read, walk| match (read, walk) {
            (_, Walk::Foreign) => true,
            (Walk::Trusted(a), Walk::Unkeyed(b)) | (Walk::Unkeyed(a), Walk::Trusted(b)) => a == b,
            _ => false,
        })
    }

    fn matches(&self, now: &Self, passes: impl Fn(&Walk, &Walk) -> bool) -> bool {
        let walks = match (&self.walks, &now.walks) {
            (None, None) => true,
            (Some(read), Some(now)) => {
                read.len() == now.len()
                    && (read.iter().zip(now))
                        .all(|(a, b)| a.trusted() == b.trusted() || passes(a, b))
            }
            _ => false,
        };
        self.own == now.own && walks
    }

    /// The same facts as they are now.
    pub(super) fn again(&self, tx: &Transaction<'_>, wt: &str, e: &Evidence) -> Result<Self> {
        match &self.walks {
            Some(_) => scan(tx, wt, e, None),
            None => keys(tx, wt, e),
        }
    }
}

impl Walk {
    fn trusted(&self) -> Option<&[u8; 32]> {
        match self {
            Self::Trusted(text) => Some(text),
            _ => None,
        }
    }
}

type Closures = Vec<Option<Vec<JsString>>>;

pub(super) fn load(
    tx: &Transaction<'_>,
    wt: &str,
    e: &Evidence,
    walks: Walks,
) -> Result<(Mark, Closures)> {
    match walks {
        Walks::MarkOnly => return Ok((keys(tx, wt, e)?, vec![])),
        // Delivery requires positional correspondence even without paths.
        Walks::Decode if fits(tx, wt, e)? => {}
        Walks::Slots | Walks::Decode => return Ok((keys(tx, wt, e)?, vec![None; e.files.len()])),
    }
    let mut closures = Vec::with_capacity(e.files.len());
    let mark = scan(tx, wt, e, Some(&mut closures))?;
    Ok((mark, closures))
}

#[cfg(all(test, feature = "daemon-allocator"))]
pub(in crate::hook_read) fn closures(
    tx: &Transaction<'_>,
    wt: &str,
    e: &Evidence,
) -> Result<Closures> {
    load(tx, wt, e, Walks::Decode).map(|(_, closures)| closures)
}

/// What `load` with `Walks::Decode` will have to find again.
pub(super) fn mark(tx: &Transaction<'_>, wt: &str, e: &Evidence) -> Result<Mark> {
    match fits(tx, wt, e)? {
        true => scan(tx, wt, e, None),
        false => keys(tx, wt, e),
    }
}

/// Whether the walks that count here are few enough to be decoded, by their
/// sizes alone. `updated_by` lies behind the text in its row, so this ends with
/// the first list that is too much.
fn fits(tx: &Transaction<'_>, wt: &str, e: &Evidence) -> Result<bool> {
    let mut q = tx.prepare(
        "SELECT octet_length(t.closure_paths),t.updated_by,p.key
        FROM test_file_keys k LEFT JOIN test_files t USING(project,path)
        LEFT JOIN main.test_file_keys p ON p.worktree_id=t.updated_by AND p.project=t.project AND p.path=t.path
        WHERE k.worktree_id=?1 ORDER BY k.project,k.path",
    )?;
    let (mut rows, mut left) = (q.query([wt])?, HOOKS_READ.0);
    for f in &e.files {
        let row = rows.next()?.ok_or_else(changed)?;
        let owner = row.get_ref(1)?.as_str_or_null()?;
        let peer = row.get_ref(2)?.as_str_or_null()?;
        if f.keyed && (owner == Some(wt) || peer == Some(&f.key)) {
            match left.checked_sub(row.get::<_, i64>(0)? as usize) {
                Some(rest) => left = rest,
                None => return Ok(false),
            }
        }
    }
    Ok(true)
}

fn changed() -> Error {
    Moved::sql("inventory changed")
}

/// Without the walks: that the keys are those of the publication.
fn keys(tx: &Transaction<'_>, wt: &str, e: &Evidence) -> Result<Mark> {
    let own = own(tx, wt)?;
    let mut q = tx.prepare(&format!(
        "SELECT k.project,k.path,k.key,{KEY_REVISION} FROM test_file_keys k
        WHERE k.worktree_id=?1 ORDER BY k.project,k.path"
    ))?;
    let mut rows = q.query([wt])?;
    for f in &e.files {
        listed(rows.next()?.ok_or_else(changed)?, 3, f, e)?;
    }
    match rows.next()? {
        Some(_) => Err(changed()),
        None => Ok(Mark { own, walks: None }),
    }
}

/// The row of this file, as the engine published it.
fn listed(row: &Row<'_>, revision: usize, f: &File, e: &Evidence) -> Result<()> {
    if row.get_ref(0)?.as_str()? != f.project
        || row.get_ref(1)?.as_str()? != f.path
        || row.get_ref(2)?.as_str_or_null()? != f.verified_key()
        || row.get::<_, i64>(revision)? != e.revision
    {
        return Err(changed());
    }
    Ok(())
}

fn own(tx: &Transaction<'_>, wt: &str) -> Result<[u8; 32]> {
    let mut digest = Sha256::new();
    let mut left = BYTES;
    let mut charge = |text: &str| hash_text(&mut digest, &mut left, Some(text));
    tx.query_row("SELECT root FROM worktrees WHERE id=?", [wt], |r| {
        charge(r.get_ref(0)?.as_str()?)
    })?;
    let mut meta = tx.prepare(
        "SELECT key,value FROM meta WHERE key IN (
            'refined.'||?1, 'awaiting-install.'||?1, 'install-command.'||?1,
            'command-hold:'||?1, 'optimizer-off.'||?1, 'head-move.'||?1,
            'dev.ledger.'||?1||'.stamp'
        ) ORDER BY key",
    )?;
    let mut rows = meta.query([wt])?;
    while let Some(row) = rows.next()? {
        charge(row.get_ref(0)?.as_str()?)?;
        charge(row.get_ref(1)?.as_str()?)?;
    }
    Ok(digest.finalize().into())
}

fn scan(
    tx: &Transaction<'_>,
    wt: &str,
    e: &Evidence,
    mut closures: Option<&mut Closures>,
) -> Result<Mark> {
    let own = own(tx, wt)?;
    let mut walks = Vec::with_capacity(e.files.len());
    // The ordered walk is released at inventory ack. Trust the captured list
    // only for our publication or a peer still holding the same non-null key.
    let mut q = tx.prepare(&format!(
        "SELECT k.project,k.path,k.key,t.closure_paths,t.updated_by,p.key,{KEY_REVISION}
        FROM test_file_keys k LEFT JOIN test_files t USING(project,path)
        LEFT JOIN main.test_file_keys p ON p.worktree_id=t.updated_by AND p.project=t.project AND p.path=t.path
        WHERE k.worktree_id=?1 ORDER BY k.project,k.path"
    ))?;
    let mut rows = q.query([wt])?;
    let mut walk_bytes = WALK_HASH_BYTES;
    let mut hash = |text: &str| -> Result<[u8; 32]> {
        let mut digest = Sha256::new();
        hash_text(&mut digest, &mut walk_bytes, Some(text))?;
        Ok(digest.finalize().into())
    };
    let (mut decode_bytes, mut paths) = HOOKS_READ;
    for f in &e.files {
        let row = rows.next()?.ok_or_else(changed)?;
        listed(row, 6, f, e)?;
        let owner = row.get_ref(4)?.as_str_or_null()?;
        let peer = row.get_ref(5)?.as_str_or_null()?;
        if !f.keyed || (owner != Some(wt) && peer != Some(&f.key)) {
            walks.push(match (owner, peer) {
                _ if !f.keyed => Walk::Absent,
                (_, Some(_)) => Walk::Foreign,
                (Some(_), None) => Walk::Unkeyed(hash(row.get_ref(3)?.as_str()?)?),
                _ => Walk::Absent,
            });
            if let Some(out) = &mut closures {
                out.push(None);
            }
            continue;
        }
        let raw = row.get_ref(3)?.as_str()?;
        walks.push(Walk::Trusted(hash(raw)?));
        // The guard compares exact bytes. Only the initial projection needs
        // to materialize the captured walk.
        let Some(out) = &mut closures else { continue };
        // Missing walks suppress coverage hints and command denials. Never
        // use a prefix as a complete walk or drop test news for their sake.
        if raw.len() > decode_bytes || paths == 0 {
            out.clear();
            out.resize_with(e.files.len(), || None);
            closures = None;
            continue;
        }
        decode_bytes -= raw.len();
        let Value::Array(values) = parse(raw).map_err(|_| Error::InvalidQuery)? else {
            return Err(Error::InvalidQuery);
        };
        if values.is_empty() {
            return Err(Error::InvalidQuery);
        }
        if values.len() > paths {
            out.clear();
            out.resize_with(e.files.len(), || None);
            closures = None;
            continue;
        }
        paths -= values.len();
        let list = values
            .into_iter()
            .map(|v| match v {
                Value::String(p) => Ok(p),
                _ => Err(Error::InvalidQuery),
            })
            .collect::<Result<_>>()?;
        out.push(Some(list));
    }
    if rows.next()?.is_some() {
        return Err(changed());
    }
    let walks = Some(walks);
    Ok(Mark { own, walks })
}
