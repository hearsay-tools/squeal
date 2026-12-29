//! The live checkpoint asks before a claimed flight leaves. These reads
//! explain the warm-up only: never grow a closure, key or observation.
use super::*;

impl WorktreeEngine {
    pub fn observe_warmup(&mut self, checkpoint: &str, asked: impl Fn(&TestFileRef) -> bool) {
        for f in &mut self.flights {
            let Some((Value::Object(options), _)) = &mut f.unsent else {
                continue;
            };
            if f.warmup.is_none()
                && f.tier.files.iter().zip(&f.files).any(|(&id, file)| {
                    asked(file)
                        && self
                            .scheduler
                            .selected(f.tier.id, id)
                            .is_some_and(|w| !w.second)
                })
            {
                options.insert("observeIgnored", true);
                f.warmup = Some(checkpoint.to_owned());
            }
        }
    }

    pub fn pending_warmup(&self, checkpoint: &str) -> bool {
        self.flights.first().and_then(|f| f.warmup.as_deref()) == Some(checkpoint)
    }

    /// Only accepted files from this exact report. No `reads` entry means
    /// unobserved, distinct from an observed file with no ignored reads.
    pub fn ignored_reads(&self) -> io::Result<HashMap<TestFileRef, Vec<String>>> {
        let mut files = HashMap::new();
        let Some(report) = self.flights.first().and_then(Flight::valid_report) else {
            return Ok(files);
        };
        let Some(index) = self.inventory.index.as_ref() else {
            return Ok(files);
        };
        let Some(run) = self.pending_run() else {
            return Ok(files);
        };
        let accepted: HashSet<_> = run
            .batch
            .files
            .iter()
            .filter(|f| f.decision == Decision::Accepted)
            .map(|f| &f.file)
            .collect();
        for read in report["reads"].as_array().into_iter().flatten() {
            let Some(file) = TestFileRef::from_json(&read["testFile"]) else {
                continue;
            };
            if !accepted.contains(&file) {
                continue;
            }
            let Some(key) = index.get(&self.ledger, &file) else {
                continue;
            };
            let (Some(paths), Some(dirs)) =
                (read["paths"].as_array(), read["directories"].as_array())
            else {
                continue;
            };
            let inputs: HashSet<_> = key.inputs.iter().copied().collect();
            let listings: HashSet<_> = key.listings.iter().filter_map(|(id, _)| *id).collect();
            let mut candidates = Vec::new();
            for path in paths.iter().filter_map(Value::as_str) {
                if crate::paths::validate(path.as_bytes()).is_err() {
                    continue;
                }
                if let Some(id) = self.ledger.paths().lookup(path.as_bytes())
                    && (inputs.contains(&id) || self.keying.observed_path(&self.ledger, &file, id))
                {
                    continue;
                }
                candidates.push(path.to_owned());
            }
            for dir in dirs.iter().filter_map(Value::as_str) {
                if crate::paths::validate(dir.as_bytes()).is_err() {
                    continue;
                }
                if let Some(id) = self.ledger.paths().lookup(dir.as_bytes())
                    && listings.contains(&id)
                {
                    continue;
                }
                candidates.push(format!("{dir}/"));
            }
            files.insert(file, candidates);
        }
        let paths = files
            .values()
            .flatten()
            .map(|s| s.trim_end_matches('/'))
            .collect();
        let ignored = self.listing.ignored_reads(&paths)?;
        for names in files.values_mut() {
            names.retain(|p| ignored.contains(p.trim_end_matches('/')));
            squeal_keys::js::sort_utf16(names);
            names.dedup();
        }
        Ok(files)
    }
}
