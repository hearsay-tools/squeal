//! The same index observation that bars dispatch owns the merge hold (011 C6).
use super::{get, invalid, put};
use rusqlite::{Result, Transaction};
use squeal_engine::revision::{Ledger, Staged};
use squeal_json::{object, parse, to_string};

pub(super) struct Change {
    since: i64,
    paths: Vec<String>,
    count: usize,
}

impl Change {
    pub fn capture(ledger: &Ledger, stage: &Staged) -> Result<Option<Self>> {
        let Some(now) = &stage.head().unmerged else {
            // An unreadable index does not prove that the conflict ended.
            return Ok(None);
        };
        let last = ledger.head().and_then(|h| h.unmerged.as_ref());
        if last == Some(now) || (ledger.head().is_none() && now.is_empty()) {
            return Ok(None);
        }
        let paths = now
            .iter()
            .take(50)
            .map(|p| {
                let name = ledger
                    .paths()
                    .require(*p)
                    .map_err(|e| invalid(e.to_string()))?;
                Ok(String::from_utf8_lossy(name).into_owned())
            })
            .collect::<Result<_>>()?;
        Ok(Some(Self {
            since: stage.created_at(),
            paths,
            count: now.len(),
        }))
    }

    pub fn write(&self, tx: &Transaction<'_>, id: &str, revision: i64) -> Result<()> {
        let key = format!("merge-hold:{id}");
        if self.count == 0 {
            tx.execute("DELETE FROM meta WHERE key=?", [key])?;
            return Ok(());
        }
        // Partial resolution is the same hold. Keep its identity for the hooks.
        let first = get(tx, &key)?
            .and_then(|s| parse(&s).ok())
            .and_then(|v| Some((v["since"].as_i64()?, v["revision"].as_i64()?)));
        let (since, revision) = first.unwrap_or((self.since, revision));
        let row = object! {"v"=>1i64,"since"=>since,"revision"=>revision,
        "paths"=>self.paths.clone(),"count"=>self.count as i64};
        put(tx, &key, &to_string(&row))
    }
}
