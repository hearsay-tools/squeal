//! Additional SQL facts not covered by the test-news guard.
use super::{Evidence, Moved, Walks};
use crate::sql_budget::{WALK_HASH_BYTES, hash_text};
use rusqlite::{Error, Result, Transaction};
use sha2::{Digest, Sha256};
use squeal_json::{JsString, Value, parse};

pub(super) type Mark = [u8; 32];
type Closures = Vec<Option<Vec<JsString>>>;

pub(super) fn load(
    tx: &Transaction<'_>,
    wt: &str,
    e: &Evidence,
    walks: Walks,
) -> Result<(Mark, Closures)> {
    match walks {
        Walks::MarkOnly => return Ok((mark(tx, wt, e)?, vec![])),
        // Delivery requires positional correspondence even without paths.
        Walks::Slots => return Ok((mark(tx, wt, e)?, vec![None; e.files.len()])),
        Walks::Decode => {}
    }
    let mut closures = Vec::with_capacity(e.files.len());
    let mark = scan(tx, wt, e, Some(&mut closures))?;
    Ok((mark, closures))
}

pub(super) fn mark(tx: &Transaction<'_>, wt: &str, e: &Evidence) -> Result<Mark> {
    scan(tx, wt, e, None)
}

fn scan(
    tx: &Transaction<'_>,
    wt: &str,
    e: &Evidence,
    mut closures: Option<&mut Closures>,
) -> Result<Mark> {
    let changed = || Moved::sql("inventory changed");
    let mut digest = Sha256::new();
    let mut left = 4 * 1024 * 1024usize;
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
    charge("")?;
    // The ordered walk is released at inventory ack. Trust the captured list
    // only for our publication or a peer still holding the same non-null key.
    let mut q = tx.prepare(
        "SELECT k.project,k.path,k.key,t.closure_paths,t.updated_by,p.key,k.revision
        FROM test_file_keys k LEFT JOIN test_files t USING(project,path)
        LEFT JOIN test_file_keys p ON p.worktree_id=t.updated_by AND p.project=t.project AND p.path=t.path
        WHERE k.worktree_id=? ORDER BY k.project,k.path",
    )?;
    let mut rows = q.query([wt])?;
    let mut walk_bytes = WALK_HASH_BYTES;
    let mut decode_bytes = 4 << 20;
    let mut paths = 65536usize;
    for f in &e.files {
        let row = rows.next()?.ok_or_else(changed)?;
        if row.get_ref(0)?.as_str()? != f.project
            || row.get_ref(1)?.as_str()? != f.path
            || row.get_ref(2)?.as_str_or_null()? != f.verified_key()
            || row.get::<_, i64>(6)? != e.revision
        {
            return Err(changed());
        }
        let owner = row.get_ref(4)?.as_str_or_null()?;
        let peer = row.get_ref(5)?.as_str_or_null()?;
        if !f.keyed || (owner != Some(wt) && peer != Some(&f.key)) {
            hash_text(&mut digest, &mut walk_bytes, Some(""))?;
            if let Some(out) = &mut closures {
                out.push(None);
            }
            continue;
        }
        let raw = row.get_ref(3)?.as_str()?;
        hash_text(&mut digest, &mut walk_bytes, Some(raw))?;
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
    Ok(digest.finalize().into())
}
