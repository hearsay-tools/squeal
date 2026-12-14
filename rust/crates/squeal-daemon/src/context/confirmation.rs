//! Compare an original registration with a live publication. No new read of
//! the latest states, no scheduling, no transfer of the live header or views.
use super::*;
use crate::hook_read::Inputs;
use sha2::{Digest, Sha256};
use squeal_json::{array, to_string};
use squeal_keys::digest::{hex, sha256, sha256_text};

pub struct Confirmed<'a> {
    pub header: header::Header,
    pub known: &'a [header::Failure],
}

pub(super) fn policy(ext: &External) -> [u8; 32] {
    let p = ext.policy();
    let settled = array![
        p.policy.clone(),
        &p.problems,
        p.unparsed,
        &p.unknown_keys,
        ext.head()
    ];
    sha256(&[to_string(&settled).as_bytes()])
}

/// The test-news guard already hashes membership, the consumer's prior view,
/// checks, origins, keys, local run witnesses, ledger stamp and peer growth.
/// Also bind every closure (including passes), not just failure attribution.
pub(super) fn witness(
    tx: &Transaction<'_>,
    pin: &Pin,
    policy: [u8; 32],
    tests: Option<[u8; 32]>,
) -> Result<Option<String>> {
    let Some(tests) = tests else { return Ok(None) };
    let mut hash = Sha256::new();
    hash.update(tests);
    hash.update(policy);
    let wt = &pin.key().identity().worktree_id;
    let mut left = 4 * 1024 * 1024usize;
    let mut charge = |s: Option<&str>| -> Result<()> {
        let Some(s) = s else {
            hash.update(u64::MAX.to_le_bytes());
            return Ok(());
        };
        left = left.checked_sub(s.len()).ok_or(Error::InvalidQuery)?;
        hash.update((s.len() as u64).to_le_bytes());
        hash.update(s);
        Ok(())
    };
    for k in [
        Slot::RegistrationOwed,
        Slot::Groups,
        Slot::SlowTier,
        Slot::Holds,
        Slot::Revision,
    ] {
        charge(Some(&to_string(&slot(tx, pin, k)?)))?;
    }
    // The publication's durable guard also fences these through projection.
    let mut meta = tx.prepare(
        "SELECT key,value FROM meta WHERE key IN (
            'refined.'||?1, 'awaiting-install.'||?1, 'install-command.'||?1,
            'command-hold:'||?1, 'optimizer-off.'||?1, 'head-move.'||?1
        ) ORDER BY key",
    )?;
    let mut rows = meta.query([wt])?;
    while let Some(row) = rows.next()? {
        charge(Some(row.get_ref(0)?.as_str()?))?;
        charge(Some(row.get_ref(1)?.as_str()?))?;
    }
    charge(None)?;
    let mut q = tx.prepare("SELECT k.project,k.path,t.closure_paths,t.updated_by,p.key
        FROM test_file_keys k LEFT JOIN test_files t USING(project,path)
        LEFT JOIN test_file_keys p ON p.worktree_id=t.updated_by AND p.project=t.project AND p.path=t.path
        WHERE k.worktree_id=? ORDER BY k.project,k.path")?;
    let mut rows = q.query([wt])?;
    while let Some(row) = rows.next()? {
        for i in 0..5 {
            charge(row.get_ref(i)?.as_str_or_null()?)?;
        }
    }
    Ok(Some(hex(&hash.finalize())))
}

impl Registration {
    /// Inside the original pin's `Cut::project` callback only. Use its result
    /// only if projection and its final guard succeed. `None` is a different
    /// or unwitnessed seed. An error is not permission to retry as history.
    pub fn confirm(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        i: &Inputs<'_>,
    ) -> Result<Option<Confirmed<'_>>> {
        if pin != &self.pin
            || !pin.current(tx)?
            || i.external.worktree() != self.worktree()
            || !i.evidence.fresh
            || !i.evidence.ready
            || i.evidence.quiet
        {
            return Err(Error::InvalidQuery);
        }
        let Some(saved) = self.recorded().filter(|s| s.witnessed()) else {
            return Ok(None);
        };
        let tests = i
            .read
            .registration_digest(pin, true)
            .ok_or(Error::InvalidQuery)?;
        if i.status.phase_override
            || witness(tx, pin, policy(i.external), Some(tests))? != saved.witness
        {
            return Ok(None);
        }
        // A later heartbeat proves nothing about the original presence. Keep
        // that observation, and require equality of every other header fact.
        let mut live = i.status.raw.as_object().ok_or(Error::InvalidQuery)?.clone();
        live.insert("daemon", saved.header["daemon"].clone());
        if to_string(&Value::Object(live)) != to_string(&saved.header) {
            return Ok(None);
        }
        let failures = producer::annotate(
            tx,
            pin,
            &i.read,
            recorded::failures(&i.status.states),
            &i.external.rules,
        )?;
        if sha256_text(&to_string(&Value::Array(failures))) != saved.failures {
            return Ok(None);
        }
        Ok(Some(Confirmed {
            header: header::Header::decode(&saved.header, i.evidence.fresh).map_err(invalid)?,
            known: &saved.known,
        }))
    }
}
