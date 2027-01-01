use super::{Check, Known};
use crate::{
    registration::projection,
    sql_budget::{BYTES, CHECKS},
};
use squeal_engine::assembly::FileDetailView;
use std::io::{self, ErrorKind::FileTooLarge};

pub(super) struct Budget {
    bytes: usize,
    checks: usize,
}
impl Budget {
    pub(super) fn new(files: usize, hosts: usize, registration: &str) -> io::Result<Self> {
        projection::hook_inventory(files, hosts)?;
        let mut budget = Self {
            bytes: BYTES,
            checks: CHECKS,
        };
        budget.charge(registration.len())?;
        Ok(budget)
    }
    fn charge(&mut self, n: usize) -> io::Result<()> {
        self.bytes = self.bytes.checked_sub(n).ok_or(FileTooLarge)?;
        Ok(())
    }
    pub(super) fn admit(&mut self, row: &FileDetailView<'_>) -> io::Result<()> {
        let f = &row.file;
        for s in [
            f.project,
            f.path,
            f.key,
            row.owner.and_then(|g| g.name.as_str()).unwrap_or_default(),
            row.dependencies,
            row.runtime,
            row.view.unwrap_or_default(),
        ] {
            self.charge(s.len())?;
        }
        if let Some(k) = f.known {
            self.history(k)?;
        }
        Ok(())
    }
    fn history(&mut self, k: &Known) -> io::Result<()> {
        self.checks = self
            .checks
            .checked_sub(k.states.len())
            .ok_or(FileTooLarge)?;
        for s in [
            Some(&k.run.run_id),
            Some(&k.run.worktree),
            k.run.commit.as_ref(),
            k.key.as_ref(),
            k.remote.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            self.charge(s.len())?;
        }
        for state in &k.states {
            if let Some(fp) = &state.fingerprint {
                self.charge(fp.as_str().map_or_else(|| fp.len_utf16() * 2, str::len))?;
            }
            if let Check::Test(name) = &state.check {
                // JsString stores ill-formed names as UTF-16, never lossy TEXT.
                self.charge(name.as_str().map_or_else(|| name.len_utf16() * 2, str::len))?;
            }
        }
        Ok(())
    }
}

#[test]
fn checks_and_all_projected_run_fields_share_the_admission_budget() {
    use super::{Outcome, Provenance, Run};
    use squeal_engine::outcomes::State;
    use squeal_json::JsString;
    let known = Known {
        run: Provenance {
            worktree: "w".into(),
            run_id: "run".into(),
            revision: 1,
            commit: Some("sha".into()),
            dirty: false,
        },
        key: Some("key".into()),
        remote: Some("peer".into()),
        recorded_at: 4,
        seen_at: None,
        states: vec![State {
            check: Check::Test(JsString::from_utf16(vec![0xd800])),
            outcome: Outcome::Pass,
            duration_ms: None,
            location: None,
            summary: Some("not projected".into()),
            fingerprint: Some("fp".into()),
        }],
    };
    // 1 + 3 + 3 + 3 + 4 + 2 + 2; no diagnostic charge or replacement character.
    let mut budget = Budget {
        bytes: 18,
        checks: 1,
    };
    budget.history(&known).unwrap();
    assert_eq!(budget.bytes, 0);
    assert_eq!(Run::from(&known).checks[0].check, known.states[0].check);
    for (bytes, checks) in [(17, 1), (18, 0)] {
        assert_eq!(
            Budget { bytes, checks }.history(&known).unwrap_err().kind(),
            FileTooLarge
        );
    }
}

#[test]
fn a_whole_hook_inventory_is_not_a_socket_detail_page() {
    assert!(Budget::new(2789, 1, "id").is_ok());
    let mut budget = Budget::new(crate::test_news::FILES, 2048, "id").unwrap();
    budget.charge(BYTES - 2).unwrap();
    assert_eq!(budget.charge(1).unwrap_err().kind(), FileTooLarge);
    assert!(Budget::new(crate::test_news::FILES + 1, 0, "id").is_err());
    assert!(Budget::new(1, 2049, "id").is_err());
}
