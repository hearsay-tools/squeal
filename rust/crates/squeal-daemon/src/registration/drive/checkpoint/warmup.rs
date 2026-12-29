//! The `ignored-reads:` worktree record of 001-307. Only this checkpoint's
//! accepted runs, capped before the record goes to the writer.
use super::*;
use squeal_json::{Object, Value, object, to_string};

#[derive(Default)]
pub(super) struct Reads(HashMap<TestFileRef, (String, Value)>);

impl Reads {
    pub(super) fn capture(
        &mut self,
        engine: &WorktreeEngine,
        selected: &HashMap<TestFileRef, Input>,
    ) {
        let run = &engine.pending_run().unwrap().batch.run.run_id;
        let files = match engine.ignored_reads() {
            Ok(files) => files,
            Err(e) => {
                eprintln!("warmup {run}: cannot classify ignored reads: {e}");
                return;
            }
        };
        for (file, mut paths) in files {
            if !selected.get(&file).is_some_and(|i| i.asked) {
                continue;
            }
            let more = paths.len().saturating_sub(50);
            paths.truncate(50);
            self.0.insert(
                file,
                (run.clone(), object! {"paths"=>paths, "more"=>more as i64}),
            );
        }
    }

    pub(super) fn record(&self, active: &Active) -> String {
        let mut files = Object::new();
        for (file, (run, reads)) in &self.0 {
            if active.selected.get(file).and_then(|i| i.run.as_ref()) == Some(run) {
                files.insert(format!("{}\0{}", file.project, file.path), reads.clone());
            }
        }
        to_string(
            &object! {"checkpoint"=>&active.id, "revision"=>active.since, "files"=>Value::Object(files)},
        )
    }
}

pub(super) fn store(tx: &rusqlite::Transaction<'_>, wt: &str, reads: &str) -> rusqlite::Result<()> {
    crate::registration::notes::set(tx, &format!("ignored-reads:{wt}"), reads)
}
