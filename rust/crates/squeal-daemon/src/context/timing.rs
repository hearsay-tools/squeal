use super::*;
use header::{BoundFile, CompletedTier, Timings};

pub(super) struct Measurement {
    size: usize,
    delays: Vec<f64>,
    completed: Vec<CompletedTier>,
    widths: Value,
    empty: J,
}
impl Measurement {
    pub fn read(tx: &Transaction<'_>, id: &str) -> Result<Self> {
        let row = meta(
            &Snapshot::borrowed(tx, StoreKind::Main),
            "edit-timings:",
            id,
        )?;
        let mut m = Self {
            size: Timings::default().tier_size,
            delays: vec![],
            completed: vec![],
            widths: Value::Null,
            empty: J::new(),
        };
        if let Some(size) = number(&row["tierSize"])
            && row["widths"].as_object().is_some()
        {
            m.size = (size as usize).max(1);
            m.widths = row["widths"].clone();
            for f in row["firsts"].as_array().into_iter().flatten() {
                if number(&f["revision"]).is_some()
                    && let Some(n) = number(&f["delayMs"])
                {
                    m.delays.push(n)
                }
            }
            for t in row["tiers"].as_array().into_iter().flatten() {
                let (Some(run), Some(estimate_ms)) =
                    (t["runId"].as_str(), number(&t["estimateMs"]))
                else {
                    continue;
                };
                let tier = tx
                    .query_row(
                        "SELECT started_at,ended_at FROM runs WHERE worktree_id=? AND id=?
                     AND end_state='completed' AND ended_at IS NOT NULL",
                        (id, run),
                        |r| {
                            Ok(CompletedTier {
                                started_at: r.get(0)?,
                                ended_at: r.get(1)?,
                                estimate_ms,
                            })
                        },
                    )
                    .optional()?;
                if let Some(tier) = tier {
                    m.completed.push(tier)
                }
            }
        }
        Ok(m)
    }
    pub fn timings(&self) -> Timings<'_> {
        Timings {
            tier_size: self.size,
            first_delays: &self.delays,
            completed: &self.completed,
        }
    }
    pub fn bound(&self, tx: &Transaction<'_>, file: &repos::TestFileRef) -> Result<BoundFile<'_>> {
        let width = &self.widths[file.project.as_str()];
        let (width, part) = number(&width["width"])
            .zip(width["part"].as_js_str())
            .unwrap_or((1., &self.empty));
        let mut q = tx.prepare(
            "SELECT c.kind,r.duration_ms FROM results r JOIN checks c ON c.id=r.check_id
             WHERE c.project=?1 AND c.test_path=?2 AND r.key=(
               SELECT r2.key FROM results r2 JOIN checks c2 ON c2.id=r2.check_id
               WHERE c2.project=?1 AND c2.test_path=?2
               ORDER BY r2.recorded_at DESC,r2.rowid DESC LIMIT 1
             ) ORDER BY c.kind,c.full_name",
        )?;
        let mut rows = q.query((&file.project, &file.path))?;
        let (mut longest, mut total, mut ms) = (0.0_f64, 0., None);
        while let Some(r) = rows.next()? {
            let time: f64 = r.get(1)?;
            if r.get_ref(0)?.as_str()? == "file" {
                longest = longest.max(time)
            } else {
                total += time
            }
            ms = Some(longest.max(total));
        }
        Ok(BoundFile { ms, width, part })
    }
}
