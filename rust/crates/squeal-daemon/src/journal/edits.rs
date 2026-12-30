//! 032-1176. The engine names edit moves; results do not rewrite this row.
//! A fresh hook resolves an open move from its actual current-key evidence.
use super::*;
use rusqlite::OptionalExtension;
use squeal_json::{Object, array, parse, to_string};

#[derive(Default)]
pub(super) struct Edits {
    revision: Option<i64>,
}

impl Edits {
    pub fn publish(
        &mut self,
        engine: &WorktreeEngine,
        writer: &Writer,
        scratch: &Scratch,
    ) -> io::Result<()> {
        let c = engine.control();
        if !c.ready || engine.partial_inventory() || self.revision == Some(c.revision) {
            return Ok(());
        }
        self.revision = Some(c.revision);
        let attended = writer::snapshot(scratch, StoreKind::Main, |tx| {
            tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM consumers WHERE worktree_id=?)",
                [engine.worktree()],
                |r| r.get::<_, bool>(0),
            )
        })?;
        if !attended {
            return Ok(());
        }
        let view = engine.status_view();
        let mut files = std::collections::HashSet::new();
        let mut moved = Object::new();
        for f in view.edit_files(false, || false) {
            let id = format!("{}\0{}", f.project, f.path);
            files.insert(id.clone());
            if let Some((m, _)) = f.edit {
                moved.insert(id, array![m.closed.is_none().then_some(m.first), m.last]);
            }
        }
        // Bound by the same inventory admission as a hook, never an unbounded
        // history. A rejected capture must not look like completed edits.
        if files.len() > crate::test_news::FILES {
            return Err(io::Error::other(
                "edit attribution exceeds hook inventory bound",
            ));
        }
        let id = engine.worktree().to_owned();
        let revision = c.revision;
        let job = Job::journal(id.clone(), Priority::Ledger, move |tx, _| {
            let attended: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM consumers WHERE worktree_id=?)",
                [&id],
                |r| r.get(0),
            )?;
            if !attended {
                return Ok(((), writer::Effect::Unchanged));
            }
            let name = format!("rekeyed.{id}");
            let before: Option<String> = tx
                .query_row("SELECT value FROM meta WHERE key=?", [&name], |r| r.get(0))
                .optional()?;
            let row = match before.as_deref().map(parse) {
                None => Object::new(),
                Some(Ok(Value::Object(o))) => o,
                _ => return Err(rusqlite::Error::InvalidQuery),
            };
            let mut row: Object = row
                .iter()
                .filter(|(name, _)| name.as_str().is_some_and(|s| files.contains(s)))
                .map(|(name, entry)| (name.clone(), entry.clone()))
                .collect();
            for (file, entry) in moved.iter() {
                row.insert(file.clone(), entry.clone());
            }
            if !row.is_empty() {
                // Not a test-file id. Legacy readers safely skip it. The live
                // consumer's cursor prunes it with this edit, as other marks.
                row.insert("native", array![Value::Null, revision]);
            }
            let value = to_string(&Value::Object(row));
            if before.as_deref() != Some(&value) && (before.is_some() || value != "{}") {
                tx.execute(
                    "INSERT INTO meta(key,value) VALUES (?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                    (&name, value),
                )?;
                return Ok(((), writer::Effect::Settlement));
            }
            Ok(((), writer::Effect::Unchanged))
        });
        Request::new(job).wait(writer)
    }
}
