//! Bounds are per side, before copying producer text or old views. Recheck
//! the exact stamp, marks and *all* views (seed also deletes pass rows).
use super::{Budget, Consumer, Side, patch};
use rusqlite::{Connection, Error, Result, types::ValueRef};
use sha2::{Digest, Sha256};

// An ordinary seed may replace an old generation. Do not infer the right
// to do so from a damaged stamp before irreversible Main admission.
fn validate_stamp(raw: &str, c: &Consumer) -> Result<()> {
    let value = squeal_json::parse(raw).map_err(|_| Error::InvalidQuery)?;
    let Some([session, agent, generation, serial]) = value.as_array().map(Vec::as_slice) else {
        return Err(Error::InvalidQuery);
    };
    let token = generation
        .as_str()
        .and_then(|s| s.strip_prefix('g'))
        .ok_or(Error::InvalidQuery)?;
    if session.as_str() != Some(&c.session_id)
        || agent.as_str() != Some(&c.agent_id)
        || token.len() != 32
        || !token.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
        || !serial.as_i64().is_some_and(|n| (1..i64::MAX).contains(&n))
    {
        return Err(Error::InvalidQuery);
    }
    Ok(())
}

#[derive(PartialEq)]
pub(super) struct Prior {
    views: [u8; 32],
    marks: Vec<Option<String>>,
}
impl Prior {
    pub fn read(db: &Connection, side: Side, c: &Consumer, awaited: bool) -> Result<Self> {
        let mut budget = Budget::stop();
        let stamp = budget.meta(db, &patch::key(c, "dev-surface"))?;
        if let Some(raw) = &stamp {
            validate_stamp(raw, c)?;
        }
        let mut marks = vec![stamp];
        for prefix in side.marks() {
            marks.push(budget.meta(db, &patch::key(c, prefix))?);
        }
        if awaited {
            // Never restore a wait for a pass that has already completed.
            for prefix in ["pass", "awaited"] {
                marks.push(budget.meta(db, &format!("{prefix}:{}", c.worktree_id))?);
            }
        }
        let fields = match side {
            Side::Code => "measure,threshold",
            Side::Lint => "'',fingerprint",
        };
        let mut hash = Sha256::new();
        let mut stmt = db.prepare(&format!(
            "SELECT check_id,{fields},outcome,told,told_at FROM views
            WHERE worktree_id=? AND session_id=? AND agent_id=? ORDER BY 1,2"
        ))?;
        let mut rows = stmt.query([&c.worktree_id, &c.session_id, &c.agent_id])?;
        while let Some(row) = rows.next()? {
            budget.row(row)?;
            for i in 0..row.as_ref().column_count() {
                match row.get_ref(i)? {
                    ValueRef::Null => hash.update(b"N"),
                    ValueRef::Integer(n) => {
                        hash.update(b"I");
                        hash.update(n.to_le_bytes());
                    }
                    ValueRef::Real(n) => {
                        hash.update(b"F");
                        hash.update(n.to_le_bytes());
                    }
                    ValueRef::Text(s) => {
                        hash.update(b"T");
                        hash.update(s.len().to_le_bytes());
                        hash.update(s);
                    }
                    ValueRef::Blob(_) => return Err(Error::InvalidQuery),
                }
            }
        }
        Ok(Self {
            views: hash.finalize().into(),
            marks,
        })
    }
}
