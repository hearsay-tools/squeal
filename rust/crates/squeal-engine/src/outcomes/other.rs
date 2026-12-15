use super::*;
impl super::Outcomes {
    /// Do this only after the normal selection, stability and completion fences.
    pub(crate) fn other_machines(
        &mut self,
        others: &crate::keying::Others,
        index: &crate::keying::Index,
    ) {
        use squeal_remote::remote_key::machine_text;
        for f in &mut self.pending.as_mut().unwrap().files {
            let Some(other) = others.get(&f.file) else {
                continue;
            };
            if f.decision != Decision::Accepted {
                continue;
            }
            let d = &index.projects[&f.file.project].environment.descriptor;
            f.other = other
                .key
                .clone()
                .map(|k| (k, std::mem::take(&mut f.states)));
            let summary = format!(
                "ran on {}, not on the machine its key is for ({}/{}, Node {}); {}",
                machine_text(&other.actual),
                d.platform,
                d.arch,
                d.node_version,
                if f.other.is_some() {
                    "stored under the environment it ran in"
                } else {
                    "nothing stored"
                }
            );
            f.decision = Decision::Unknown;
            f.states = vec![State {
                check: Check::File,
                outcome: Outcome::Unknown,
                duration_ms: None,
                location: None,
                summary: Some(summary.into()),
                fingerprint: None,
            }];
            f.transitions.clear();
            f.retired.clear();
        }
    }
}
