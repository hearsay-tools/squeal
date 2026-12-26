use super::{
    Budget, Code, Complexity, Data, Read, Record, RegistrationLine, Result, Value, json, parse,
    plural, to_string,
};
use std::collections::{HashMap, HashSet};

pub(super) struct Unjudged {
    pub path: String,
    pub revision: i64,
    pub size: Option<i64>,
}

pub(super) fn kib(bytes: i64) -> String {
    format!("{} KiB", (bytes as f64 / 1024.).round())
}

/// Which files are counted. The planner takes the primary key of `counts`,
/// which holds the counts too: one place on the disk for each file, 3 s for
/// 5,500 files (032-714). The index has only the keys.
const COUNTED: &str = "SELECT f.path,f.blob,c.blob IS NOT NULL FROM files f
     LEFT JOIN counts c INDEXED BY counts_keys USING(blob,language,counter_version)
     WHERE f.worktree_id=? AND f.too_big=0 ORDER BY f.path";

impl Data<'_> {
    pub fn registration(
        &self,
        policy: Complexity,
        budget: &mut Budget,
    ) -> Result<(RegistrationLine, bool)> {
        let counted = budget.json(self.db, &format!("pass:{}", self.wt))?["revision"]
            .as_i64()
            .is_some();
        let spent = budget.json(self.db, &format!("uncountable:{}", self.wt))?;
        let mut stmt = self.db.prepare(COUNTED)?;
        let mut rows = stmt.query([self.wt])?;
        let (mut done, mut total) = (0, 0);
        while let Some(row) = rows.next()? {
            budget.row(row)?;
            if row.get::<_, bool>(2)? {
                done += 1;
            } else {
                let failed = &spent[row.get::<_, String>(0)?.as_str()];
                if failed["blob"] == row.get::<_, String>(1)?.as_str()
                    && failed.get("retryAt") == Some(&Value::Null)
                {
                    continue;
                }
            }
            total += 1;
        }
        let line = if counted && done == total {
            RegistrationLine {
                before: format!(
                    "Complexity: {} over {}; ",
                    plural(self.count("complexity"), "function"),
                    policy.threshold
                ),
                after: Some(" code lists them.".into()),
                in_progress: false,
            }
        } else if total == 0 {
            RegistrationLine::plain("Complexity: counting has not started.".into(), true)
        } else {
            RegistrationLine::plain(
                format!("Complexity: counting, {done} of {}.", plural(total, "file")),
                true,
            )
        };
        Ok((line, !counted))
    }
    pub fn unjudged(&self, read: Read<'_>, big_only: bool) -> Result<Vec<Unjudged>> {
        if read.since.is_none() {
            return Ok(vec![]);
        }
        let edits = json(self.db, &format!("tooBigEdits:{}", self.wt))?;
        let big: HashMap<_, _> = edits
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| Some((p[0].as_str()?, p[1].as_i64()?)))
            .collect();
        let failed = if big_only {
            Value::Null
        } else {
            json(self.db, &format!("uncountable:{}", self.wt))?
        };
        let mut paths: Vec<_> = big
            .iter()
            .filter(|(_, r)| read.own(**r))
            .map(|(p, _)| *p)
            .collect();
        if let Some(entries) = failed.as_object() {
            paths.extend(entries.iter().filter_map(|(p, f)| {
                f["editedAt"].as_i64().filter(|&r| read.own(r))?;
                p.as_str()
            }));
        }
        if paths.is_empty() {
            return Ok(vec![]);
        }
        let mut stmt = self.db.prepare(
            "SELECT f.path,f.blob,f.too_big,f.size,c.blob IS NOT NULL FROM files f
             LEFT JOIN counts c USING(blob,language,counter_version)
             WHERE f.worktree_id=? AND f.path IN (SELECT value FROM json_each(?)) ORDER BY f.path",
        )?;
        let mut rows = stmt.query((self.wt, to_string(&Value::from(paths))))?;
        let mut files = Vec::new();
        while let Some(row) = rows.next()? {
            let path: String = row.get(0)?;
            let entry = &failed[path.as_str()];
            let (revision, size) = if row.get::<_, bool>(2)? {
                (big.get(path.as_str()).copied(), Some(row.get(3)?))
            } else if entry["blob"] == row.get::<_, String>(1)?.as_str()
                && entry.get("retryAt") == Some(&Value::Null)
                && !row.get::<_, bool>(4)?
            {
                (entry["editedAt"].as_i64(), None)
            } else {
                continue;
            };
            if let Some(revision) = revision
                && read.own(revision)
            {
                files.push(Unjudged {
                    path,
                    revision,
                    size,
                });
            }
        }
        Ok(files)
    }
    pub fn too_big(
        &self,
        read: Read<'_>,
        policy: Complexity,
        next: &mut Record,
        out: &mut Code,
    ) -> Result<()> {
        let files = self.unjudged(read, true)?;
        if files.is_empty() {
            return Ok(());
        }
        let old = next
            .marks
            .get("tooBigTold")
            .and_then(|s| parse(s).ok())
            .unwrap_or(Value::Null);
        let mut paths: Vec<_> = old
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        let before = paths.len();
        let known: HashSet<_> = paths.iter().cloned().collect();
        for file in files {
            if let Some(size) = file.size
                && !known.contains(&file.path)
            {
                out.lines.push(format!(
                    "{} is {}, over the {} limit (complexity.maxFileBytes); its functions are not counted.",
                    file.path, kib(size), kib(policy.max_file_bytes)
                ));
                paths.push(file.path);
            }
        }
        if paths.len() > before && out.title.is_none() {
            out.side_notes
                .push(format!("{} too big to count", plural(paths.len() - before, "file")).into());
        }
        next.marks
            .insert("tooBigTold", to_string(&Value::from(paths)));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    /// By the shipped schema: the wide table must not be asked.
    #[test]
    fn which_files_are_counted_is_read_from_the_index_of_the_keys() {
        let sql = include_str!("../../../../../../test/contracts/store/schema.sql");
        let mut stores = sql.split("\n-- database: ");
        let code = stores.find(|s| s.starts_with("code.sqlite")).unwrap();
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch(code.split_once('\n').unwrap().1).unwrap();
        let mut plan = db
            .prepare(&format!("EXPLAIN QUERY PLAN {}", super::COUNTED))
            .unwrap();
        let steps = plan.query_map(["w"], |r| r.get::<_, String>(3)).unwrap();
        let steps = steps.collect::<rusqlite::Result<Vec<_>>>().unwrap();
        let counts = steps.iter().find(|s| s.contains("SEARCH c ")).unwrap();
        assert!(counts.contains("COVERING INDEX counts_keys"), "{steps:?}");
    }
}
