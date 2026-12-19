//! One short read snapshot per listing. Newest durations rank files even when
//! their current keys miss. No store transaction spans a runner call.
use super::{cache, runner::Runner, strings};
use squeal_json::{Value, parse};
use squeal_store::{StoreKind, read, repos::TestFileRef};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct History {
    pub seconds: HashMap<TestFileRef, f64>,
    pub direct: HashMap<String, Vec<TestFileRef>>,
    pub reads: HashMap<String, Vec<TestFileRef>>,
}
impl History {
    pub fn load(r: &Runner, narrow: bool) -> Self {
        if r.container {
            return Self::default();
        }
        let Some(store) = cache::paths(&r.root).filter(|p| p.store.is_file()) else {
            return Self::default();
        };
        read(&store.store, StoreKind::Main, |db| {
            let mut out = Self::default();
            // durationOf(newestForTestFile): all rows at the newest row's key.
            let mut query = db
                .connection()
                .prepare(
                    "SELECT max(max(CASE WHEN c.kind='file' THEN r.duration_ms ELSE 0 END),
                            sum(CASE WHEN c.kind='file' THEN 0 ELSE r.duration_ms END))
                 FROM results r JOIN checks c ON c.id=r.check_id
                 WHERE c.project=?1 AND c.test_path=?2 AND r.key=(
                   SELECT r2.key FROM results r2 JOIN checks c2 ON c2.id=r2.check_id
                   WHERE c2.project=?1 AND c2.test_path=?2
                   ORDER BY r2.recorded_at DESC,r2.rowid DESC LIMIT 1)",
                )
                .map_err(|e| db.error(e))?;
            let mut projects = HashMap::new();
            for f in &r.files {
                if let Ok(ms) = query.query_row((&f.project, &f.path), |row| row.get::<_, f64>(0)) {
                    out.seconds.insert(f.clone(), ms / 1000.);
                }
                if !narrow {
                    continue;
                }
                let (direct, reads) = projects.entry(&f.project).or_insert_with(|| {
                    let meta = |name: &str| {
                        db.meta(&format!("{name}.{}", f.project))
                            .ok()
                            .flatten()
                            .and_then(|s| parse(&s).ok())
                            .unwrap_or(Value::Null)
                    };
                    (meta("observedDirect"), meta("observed"))
                });
                for (map, entries) in [(&mut out.direct, direct), (&mut out.reads, reads)] {
                    for p in strings(&entries[f.path.as_str()]) {
                        map.entry(p).or_default().push(f.clone());
                    }
                }
            }
            Ok(out)
        })
        .unwrap_or_default()
    }
}
