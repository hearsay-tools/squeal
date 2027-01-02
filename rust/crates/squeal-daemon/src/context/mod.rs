//! Scratch-only header facts. See NOTES.md for acquisition and vote order.
mod confirmation;
mod delivery;
mod edits;
mod external;
mod newest;
mod paths;
mod producer;
mod proof;
#[cfg(feature = "daemon-allocator")]
mod quiet;
mod recorded;
mod runners;
mod seed;
mod timing;
mod warning;

use crate::registration::evidence::Evidence;
pub use confirmation::Confirmed;
pub use delivery::{Delivery, Event, Report};
pub(crate) use edits::changed;
pub(crate) use external::Inventory;
pub use external::{External, Presence};
#[cfg(test)]
pub(crate) use external::{facts, inventory};
pub use recorded::Recorded;
pub(crate) use runners::{marked as of_runner, untold as runner_untold};
#[cfg(test)]
pub(crate) use seed::FEW;
pub(crate) use seed::seed_key;
pub use seed::{Owed, Registration, Seed, forget, owed};
pub use warning::Existing;

use crate::consumers::{Facts, Key, Patch, Pin, Slot};
use rusqlite::{Error, OptionalExtension, Result, Transaction};
use squeal_hooks::{Harness, header};
use squeal_json::{JsString as J, Value, array, object, parse};
use squeal_states::{
    self as states, PolicyView,
    model::{KeyRow, Validity},
    states::WorktreeStates,
};
use squeal_store::{Snapshot, StoreKind, failed_runners::EVERY, repos};
use std::{collections::HashSet, rc::Rc};

/// The header field, as in `squeal status --json`: a live proof alone knows it.
const UNCONFIRMED: &str = "unconfirmedImports";

fn invalid<T>(_: T) -> Error {
    Error::InvalidQuery
}
fn store(e: squeal_store::StoreError) -> Error {
    match e {
        squeal_store::StoreError::Sqlite { source, .. } => source,
        _ => Error::InvalidQuery,
    }
}
fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Int(n) => Some(*n as f64),
        Value::Real(n) => Some(*n),
        _ => None,
    }
}
fn meta(s: &Snapshot<'_>, prefix: &str, id: &str) -> Result<Value> {
    Ok(states::reads::meta_json(s, &format!("{prefix}{id}"))
        .map_err(store)?
        .unwrap_or(Value::Null))
}
fn slot(tx: &Transaction<'_>, pin: &Pin, k: Slot) -> Result<Value> {
    Ok(pin.read(tx, k)?.stored().cloned().unwrap_or(Value::Null))
}

/// One pinned projection, with prior-slot comparisons made in this same transaction.
pub struct Status {
    pub header: header::Header,
    /// Base checks for policy and status summaries. Use Registration for failure blocks.
    pub known: Vec<header::Failure>,
    pub revision: i64,
    pub commit: Option<J>,
    pub hold_ids: Vec<J>,
    pub raw: Value,
    pub states: WorktreeStates,
    pub keys: Vec<KeyRow>,
    pub on_request: HashSet<String>,
    phase_override: bool,
    capture: Option<recorded::Capture>,
}

enum Basis<'a> {
    History,
    Registration,
    Live(&'a Evidence),
}

impl External {
    /// Pre-registration Stop sees historical lanes only, never a consumer view.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn absent_status(&self, tx: &Transaction<'_>, key: &Key) -> Result<Status> {
        if key.resolve(tx)?.is_some() {
            return Err(Error::InvalidQuery);
        }
        self.project(tx, key, None, Basis::History)
    }

    pub fn status(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        fresh: Option<&Evidence>,
    ) -> Result<Status> {
        self.pinned(tx, pin, fresh.map_or(Basis::History, Basis::Live))
    }

    /// Recorded Stop decisions see demoted states. Only the recorded lane
    /// marks used at delivery need the original, undemoted header.
    pub(crate) fn recorded_status(&self, tx: &Transaction<'_>, pin: &Pin) -> Result<Status> {
        self.pinned(tx, pin, Basis::Registration)
    }

    fn pinned(&self, tx: &Transaction<'_>, pin: &Pin, basis: Basis<'_>) -> Result<Status> {
        let since = slot(tx, pin, Slot::Revision)?.as_i64();
        let mut status = self.project(tx, pin.key(), since, basis)?;
        status.header.with_told_start(
            &slot(tx, pin, Slot::Liveness)?,
            self.at,
            match &self.live.header {
                squeal_presence::DaemonView::Down(d) => d.serving,
                _ => None,
            },
        );
        Ok(status)
    }

    fn project(
        &self,
        tx: &Transaction<'_>,
        key: &Key,
        since: Option<i64>,
        basis: Basis<'_>,
    ) -> Result<Status> {
        let id = &self.id;
        if key.identity().worktree_id != *id || external::command_row(tx, id)? != self.commands {
            return Err(Error::InvalidQuery);
        }
        let s = &Snapshot::borrowed(tx, StoreKind::Main);
        let row = repos::worktree(s, id).map_err(store)?;
        if row.as_ref().is_some_and(|r| r.root != self.root) {
            return Err(Error::InvalidQuery);
        }
        let latest = repos::latest_revision(s, id).map_err(store)?;
        let revision = latest.as_ref().map_or(0, |r| r.number);
        let (mut states, mut keys) = external::inventory(tx, s, id)?;
        let mut phase_override = false;
        if let Basis::Live(proof) = basis {
            if row.is_none()
                || !self.live.scanned
                || self.live.edit_down.is_some()
                || self.live.header.stopping().is_some()
            {
                return Err(Error::InvalidQuery);
            }
            phase_override = proof::check(proof, tx, id, revision, &mut keys)?;
        } else if matches!(basis, Basis::History) {
            proof::historical(&mut states)
        }
        let policy = Rc::new(self.policy.clone());
        let daemon = states::DaemonView(self.live.header.to_json());
        // The store has no queue while this daemon runs: only the engine's
        // proof, whose phases the rows then hold, tells it (032-575).
        let queue = if matches!(basis, Basis::Live(_)) || !daemon.alive() {
            states::Queue::Stored
        } else {
            states::Queue::Untold
        };
        let input = states::Inputs {
            worktree_id: id,
            worktree: row.as_ref(),
            latest: latest.as_ref(),
            root: &self.root,
            now: self.at,
            daemon: &daemon,
            queue: &queue,
            load: &|| unreachable!("header reads no load"),
            policy: &|root| (root == self.root).then(|| policy.clone() as Rc<dyn PolicyView>),
            probes: self,
            fingerprint: &self.rules,
        };
        let mut held = HashSet::new();
        if let Some(start) = self.live.started {
            for run in states::reads::runs_in_flight(s, id, start).map_err(store)? {
                held.extend(run.test_files.iter().map(repos::TestFileRef::id));
            }
        }
        let read = |states: &WorktreeStates, keys: &[KeyRow]| {
            let mut h = states::header::read_header(s, &input, states, keys, &held, &self.order)
                .map_err(store)?;
            self.repaired(&mut h.json);
            Ok::<_, Error>(h)
        };
        let mut h = read(&states, &keys)?;
        let mut holds = if row.is_some() {
            states::read_holds(s, id, self.live.started, self.at, self).map_err(store)?
        } else {
            vec![]
        };
        let mut hold_ids = self.ids(&holds)?;
        if let Some((id, hold)) = self.settings_hold() {
            holds.push(hold);
            hold_ids.push(id);
        }
        let mut extra = squeal_json::Object::new();
        // Registration and recorded Stop need context on both headers.
        let fields = if matches!(basis, Basis::Registration) {
            &mut extra
        } else {
            &mut h.json
        };
        fields.insert("holds", holds);
        fields.insert("daemon", daemon.0.clone());
        paths::header(tx, id, since, revision, fields)?;
        // A producer is not known until test_news verifies the whole file.
        // Stop policy needs only the base checks; registration joins below in Seed::record.
        let base: Vec<_> = recorded::failures(&states)
            .map(|state| Value::Object(states::known_failure(state, revision)))
            .collect();
        if let Some(installed) = paths::dependencies(tx, id, &base)? {
            fields.insert("dependenciesInstalled", installed)
        }
        if let Basis::Live(proof) = basis
            && (h.get("runnerPartPending") == Some(&Value::Bool(true)) || proof.refining)
        {
            if !proof.refining {
                return Err(Error::InvalidQuery);
            }
            h.json.insert("runnerPartPending", true);
            h.json
                .insert("listingRunners", self.policy.listing_runners());
        }
        if let Basis::Live(proof) = basis
            && proof.unconfirmed > 0
        {
            h.json.insert(UNCONFIRMED, proof.unconfirmed as i64);
        }
        let mut known = decode(&base)?;
        let capture = if matches!(basis, Basis::Registration) {
            // One state/key read. Keep its original classifications separate
            // from the historical presentation, including per-failure origins.
            let failures = recorded::failures(&states).cloned().collect();
            let mut original = h.json;
            proof::historical(&mut states);
            recorded::demote(&mut known);
            h.json = read(&states, &keys)?.json;
            for (k, v) in extra.iter() {
                original.insert(k.clone(), v.clone());
                h.json.insert(k.clone(), v.clone());
            }
            Some(recorded::Capture {
                header: Value::Object(original),
                failures,
            })
        } else {
            None
        };
        let raw = Value::Object(h.json);
        let header =
            header::Header::decode(&raw, matches!(basis, Basis::Live(_))).map_err(invalid)?;
        let commit = commit_id(s, id, &raw["commitLine"])?;
        Ok(Status {
            header,
            known,
            revision,
            commit,
            hold_ids,
            raw,
            states,
            keys,
            on_request: h.on_request,
            phase_override,
            capture,
        })
    }

    /// No established policy to fall back to. A running engine keeps its
    /// last settings instead of stopping on an unreadable edit.
    fn settings_hold(&self) -> Option<(J, Value)> {
        let cold = self
            .live
            .started
            .is_none()
            .then(|| self.loaded.cold_reason())
            .flatten();
        let reason = match (cold, self.loaded.problems.as_slice()) {
            (Some(line), [problem]) => format!("{line}: {problem}"),
            (Some(line), _) => line.into(),
            (None, _) => self.loaded.held_groups()?.to_owned(),
        };
        let id = squeal_keys::digest::sha256_text(&reason);
        let hold = object! {"cause"=>"settings","reason"=>reason,"partial"=>cold.is_none()};
        Some((squeal_text::js!["settings:", id], hold))
    }

    /// The settings load, so the reason that an engine left when they did not
    /// is none any more. The next engine replaces that row (032-908).
    fn repaired(&self, header: &mut squeal_json::Object) {
        let old = |r: &Value| {
            let why = r["reason"].as_str().unwrap_or_default();
            r["runner"] == EVERY && why.starts_with("squeal.config.json: ")
        };
        let failed = header.get("failedRunners").and_then(Value::as_array);
        if failed.is_some_and(|f| f.iter().all(old))
            && (!self.loaded.needs_previous() || self.live.started.is_some())
        {
            let rest = header.iter().filter(|(k, _)| **k != "failedRunners");
            *header = rest.map(|(k, v)| (k.clone(), v.clone())).collect();
        }
    }

    fn ids(&self, holds: &[Value]) -> Result<Vec<J>> {
        let mut ids = Vec::new();
        if holds.first().is_some_and(|h| h["cause"] == "merge") {
            ids.push("merge".into())
        }
        let mut commands: Vec<_> = self.commands["entries"]
            .as_array()
            .into_iter()
            .flatten()
            .collect();
        commands.sort_by(|a, b| {
            number(&a["since"])
                .partial_cmp(&number(&b["since"]))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for c in commands {
            let h = holds.get(ids.len()).ok_or(Error::InvalidQuery)?;
            if h["since"] != c["since"] || h["command"] != c["command"] {
                return Err(Error::InvalidQuery);
            }
            ids.push(squeal_text::js![
                "command:",
                c["token"].as_js_str().ok_or(Error::InvalidQuery)?
            ]);
        }
        if ids.len() != holds.len() || ids.iter().collect::<HashSet<_>>().len() != ids.len() {
            return Err(Error::InvalidQuery);
        }
        Ok(ids)
    }
}
fn decode(fs: &[Value]) -> Result<Vec<header::Failure>> {
    fs.iter()
        .map(|f| header::Failure::decode(f, "registration").map_err(invalid))
        .collect()
}
fn commit_id(s: &Snapshot<'_>, id: &str, line: &Value) -> Result<Option<J>> {
    let Some(commit) = line["commit"].as_js_str() else {
        return Ok(None);
    };
    let reports = meta(s, "commit-reports:", id)?;
    let updated = reports["reports"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["commit"] == line["commit"])
        .is_some_and(|r| r["updated"] == Value::Bool(true) && r.get("failed").is_none());
    Ok(Some(if updated {
        squeal_text::js![commit, "+"]
    } else {
        commit.clone()
    }))
}

/// Why a tool hook cannot end with the store alone: for the daemon's log.
#[cfg_attr(not(feature = "daemon-allocator"), allow(dead_code))]
pub(crate) type Doubt = &'static str;

#[cfg(test)]
thread_local! {
    pub(crate) static DELIVERY_PROJECTIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static STATUS_QUERIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How often a quiet hook read the walks of all test files, to the last one.
    pub(crate) static WALKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
