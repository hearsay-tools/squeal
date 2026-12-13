//! Bounds are per side, before copying producer text or old views. Recheck
//! the exact stamp, marks and *all* views (seed also deletes pass rows).
use super::{Consumer, Side, patch};
use rusqlite::{Connection, Error, OptionalExtension, Params, Result, types::ValueRef};
use sha2::{Digest, Sha256};

const MAX_ROWS: usize = 16_384;
const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Default)]
struct Budget {
    rows: usize,
    bytes: usize,
}

impl Budget {
    fn scan(
        &mut self,
        db: &Connection,
        sql: &str,
        args: impl Params,
        mut hash: Option<&mut Sha256>,
    ) -> Result<()> {
        let mut stmt = db.prepare(sql)?;
        let mut rows = stmt.query(args)?;
        while let Some(row) = rows.next()? {
            self.rows += 1;
            if self.rows > MAX_ROWS {
                return Err(Error::InvalidQuery);
            }
            for i in 0..row.as_ref().column_count() {
                let value = row.get_ref(i)?;
                if let ValueRef::Text(s) = value {
                    self.charge(s.len())?;
                }
                if let Some(h) = hash.as_mut() {
                    match value {
                        ValueRef::Null => h.update(b"N"),
                        ValueRef::Integer(n) => {
                            h.update(b"I");
                            h.update(n.to_le_bytes());
                        }
                        ValueRef::Real(n) => {
                            h.update(b"F");
                            h.update(n.to_le_bytes());
                        }
                        ValueRef::Text(s) => {
                            h.update(b"T");
                            h.update(s.len().to_le_bytes());
                            h.update(s);
                        }
                        ValueRef::Blob(_) => return Err(Error::InvalidQuery),
                    }
                }
            }
        }
        Ok(())
    }

    fn charge(&mut self, n: usize) -> Result<()> {
        self.bytes = self.bytes.saturating_add(n);
        if self.bytes > MAX_BYTES {
            return Err(Error::InvalidQuery);
        }
        Ok(())
    }

    fn meta(&mut self, db: &Connection, key: &str) -> Result<Option<String>> {
        db.query_row("SELECT value FROM meta WHERE key=?", [key], |r| {
            let text = r.get_ref(0)?.as_str()?;
            self.charge(text.len())?;
            Ok(text.to_owned())
        })
        .optional()
    }
}

#[derive(PartialEq)]
pub(super) struct Prior {
    views: [u8; 32],
    marks: Vec<Option<String>>,
}
impl Prior {
    pub fn read(db: &Connection, side: Side, c: &Consumer, awaited: bool) -> Result<Self> {
        let mut budget = Budget::default();
        let stamp = budget.meta(db, &patch::key(c, "dev-surface"))?;
        if let Some(raw) = &stamp {
            patch::replacement_serial(raw, c)?;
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
        budget.scan(
            db,
            &format!(
                "SELECT check_id,{fields},outcome,told,told_at FROM views
            WHERE worktree_id=? AND session_id=? AND agent_id=? ORDER BY 1,2"
            ),
            [&c.worktree_id, &c.session_id, &c.agent_id],
            Some(&mut hash),
        )?;
        Ok(Self {
            views: hash.finalize().into(),
            marks,
        })
    }
}

pub(super) fn bound_inputs(db: &Connection, side: Side, c: &Consumer) -> Result<()> {
    let wt = &c.worktree_id;
    let mut budget = Budget::default();
    match side {
        Side::Code => {
            for prefix in [
                "coverage",
                "recount",
                "crapRecount",
                "coverageChange",
                "pass",
                "uncountable",
            ] {
                budget.meta(db, &format!("{prefix}:{wt}"))?;
            }
            budget.scan(
                db,
                "SELECT path,blob FROM files WHERE worktree_id=? AND too_big=0",
                [wt],
                None,
            )?;
            budget.scan(db, "WITH wanted(id,m) AS (
                SELECT check_id,measure FROM states INDEXED BY states_failing WHERE worktree_id=?1 AND outcome='fail'
                UNION SELECT check_id,measure FROM views WHERE worktree_id=?1 AND session_id=?2 AND agent_id=?3 AND outcome='fail')
                SELECT c.path,c.qualified_name,w.m,s.outcome,t.kind,t.to_outcome FROM wanted w JOIN checks c ON c.id=w.id
                LEFT JOIN states s ON s.worktree_id=?1 AND s.check_id=w.id AND s.measure=w.m
                LEFT JOIN transitions t ON t.id=(SELECT id FROM transitions WHERE worktree_id=?1 AND check_id=w.id AND measure=w.m ORDER BY id DESC LIMIT 1)",
                [wt,&c.session_id,&c.agent_id], None)?;
        }
        Side::Lint => {
            budget.meta(db, &format!("lint-keying:{wt}"))?;
            for suffix in ["", ":oxlint"] {
                for prefix in [
                    "cursor", "off", "failed", "failures", "offs", "cpu-wait", "quiet", "held",
                    "release",
                ] {
                    budget.meta(db, &format!("lint-{prefix}:{wt}{suffix}"))?;
                }
            }
            budget.scan(db, "SELECT judged_fingerprint FROM states WHERE worktree_id=? AND judged_outcome='fail'", [wt], None)?;
            budget.scan(db, "SELECT c.path FROM states s JOIN checks c ON c.id=s.check_id WHERE worktree_id=? AND outcome='pending'", [wt], None)?;
        }
    }
    Ok(())
}
