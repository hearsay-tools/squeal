//! Compare an original registration with a live publication. No new read of
//! the latest states, no scheduling, no transfer of the live header or views.
use super::*;
use crate::hook_read::Inputs;
use crate::sql_budget::{BYTES, WALK_HASH_BYTES, hash_text};
use sha2::{Digest, Sha256};
use squeal_json::{array, to_string};
use squeal_keys::digest::{hex, sha256, sha256_text};

pub struct Confirmed<'a> {
    pub header: header::Header,
    pub known: &'a [header::Failure],
    pub more: header::More,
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
    let mut left = BYTES;
    let mut charge = |s: Option<&str>| hash_text(&mut hash, &mut left, s);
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
    let mut walk_bytes = WALK_HASH_BYTES;
    let mut q = tx.prepare("SELECT k.project,k.path,t.closure_paths,t.updated_by,p.key
        FROM test_file_keys k LEFT JOIN test_files t USING(project,path)
        LEFT JOIN main.test_file_keys p ON p.worktree_id=t.updated_by AND p.project=t.project AND p.path=t.path
        WHERE k.worktree_id=? ORDER BY k.project,k.path")?;
    let mut rows = q.query([wt])?;
    while let Some(row) = rows.next()? {
        for i in 0..5 {
            let bytes = if i == 2 { &mut walk_bytes } else { &mut left };
            hash_text(&mut hash, bytes, row.get_ref(i)?.as_str_or_null()?)?;
        }
    }
    Ok(Some(hex(&hash.finalize())))
}

fn queue_told(header: &mut Value) {
    let Value::Object(fields) = header else {
        return;
    };
    for name in ["slowTier", "groupTiers"] {
        let Some(mut lines) = fields.get(name).cloned() else {
            continue;
        };
        match &mut lines {
            Value::Array(groups) => groups.iter_mut().for_each(states::Queue::told_line),
            slow => states::Queue::told_line(slow),
        }
        fields.insert(name, lines);
    }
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
        i.lists.set(true); // by `witness`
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
        let live = seed::bounded(&i.status.raw);
        let live = live.as_object().ok_or(Error::InvalidQuery)?;
        // The seed had no runner to ask for this. It does not change the evidence.
        let rest = live.iter().filter(|(k, _)| **k != UNCONFIRMED);
        let mut live: squeal_json::Object = rest.map(|(k, v)| (k.clone(), v.clone())).collect();
        live.insert("daemon", saved.header["daemon"].clone());
        // The seed could not know the queue. This proof does: no file has a
        // phase the seed lacks, so its lines may say so again (032-575).
        let mut header = saved.header.clone();
        queue_told(&mut header);
        if to_string(&Value::Object(live)) != to_string(&header) {
            return Ok(None);
        }
        if let (Some(n), Value::Object(header)) = (i.status.raw.get(UNCONFIRMED), &mut header) {
            header.insert(UNCONFIRMED, n.clone());
        }
        let failures = producer::annotate(
            tx,
            pin,
            &i.read,
            recorded::failures(&i.status.states),
            &i.external.rules,
            &newest::Newest::read(tx, self.worktree())?,
        )?;
        if sha256_text(&to_string(&Value::Array(failures))) != saved.failures {
            return Ok(None);
        }
        Ok(Some(Confirmed {
            header: header::Header::decode(&header, i.evidence.fresh).map_err(invalid)?,
            known: &saved.known,
            more: saved.more,
        }))
    }
}
