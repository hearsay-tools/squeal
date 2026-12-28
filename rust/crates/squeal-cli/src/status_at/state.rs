use super::*;
use squeal_states::{model::Outcome, results::results_by_key};

impl Side {
    /// Resolve only exact (project, path, key) records, in one short read transaction.
    pub(super) fn results(&mut self, call: &Call, tree: Option<&str>) -> Result<(), String> {
        if !call.store.is_file() {
            return Ok(());
        }
        squeal_store::read(&call.store, StoreKind::Main, |db| {
            // A read-only comparison can run without the new owner. Unlike an
            // ordinary status it reads shared history, not known_states.
            if squeal_daemon::results::pending_upgrade(db, &call.common)? {
                return Ok(());
            }
            let mut proofs = checkout::Proofs::default();
            for (file, state) in &mut self.states {
                let Some(key) = state["key"].as_str().filter(|k| !k.is_empty()) else {
                    continue;
                };
                let mut records = results_by_key(db, key)?;
                records
                    .retain(|r| r.check.project == file.project && r.check.test_path == file.path);
                let Some(newest) = records.iter().rev().max_by_key(|r| r.recorded_at) else {
                    continue;
                };
                // A file's results are replaced together. Never combine proof
                // of the newest run with another producer's test cases.
                if records
                    .iter()
                    .any(|r| r.worktree_id != newest.worktree_id || r.run_id != newest.run_id)
                    || !proofs.accepts(db, call, file, newest, state)?
                {
                    self.unverified.insert(file.clone());
                    continue;
                }
                let key = &newest.key;
                let id = &newest.worktree_id;
                let kind = if tree == Some(id) {
                    "commit"
                } else if *id == call.own {
                    "own"
                } else if id.starts_with("import:") {
                    "import"
                } else {
                    "worktree"
                };
                let origin =
                    object! {"kind"=>kind,"worktreeId"=>id,"commit"=>newest.commit.clone()};
                let failed = sorted_unique(
                    records
                        .iter()
                        .filter(|r| r.outcome == Outcome::Fail)
                        .map(|r| r.check.full_name.as_deref().unwrap_or("(file-level error)")),
                );
                let mut tests = records
                    .iter()
                    .filter(|r| r.check.full_name.is_some())
                    .peekable();
                *state = if !failed.is_empty() {
                    object! {"state"=>"fail","key"=>key,"origin"=>origin,"failed"=>failed}
                } else if tests.peek().is_some() && tests.all(|r| r.outcome == Outcome::Skip) {
                    object! {"state"=>"pass","key"=>key,"origin"=>origin,"everySkipped"=>true}
                } else {
                    object! {"state"=>"pass","key"=>key,"origin"=>origin}
                };
            }
            Ok(())
        })
        .map_err(|e| e.to_string())
    }
}
