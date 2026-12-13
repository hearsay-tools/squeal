//! The seed is history. An ensure, including one in a different process, cannot
//! turn a previously observed result into a current claim.
use super::*;
use crate::consumers::Opened;
use sha2::{Digest, Sha256};
use squeal_json::to_string;
use squeal_text::detail::config::{ConfigView, ignored_config_lines};

const MAX_BYTES: usize = 1 << 20;
pub struct Seed {
    key: Key,
    at: i64,
    data: Value,
    pub header: header::Header,
    pub known: Vec<header::Failure>,
    config: ConfigView,
}

impl External {
    /// Call immediately before consumers::open, repeat_owed or open_at_stop.
    pub fn read(&self, tx: &Transaction<'_>, key: &Key, harness: Harness) -> Result<(Facts, Seed)> {
        let status = self.project(tx, key, None, None)?;
        let spawned = match &self.live.header {
            squeal_presence::DaemonView::Down(d) => d
                .starting
                .filter(|m| m.mark == squeal_presence::StartMark::Spawn)
                .map(|m| object! {"startingSince"=>m.since}),
            _ => None,
        };
        let h = &status.header;
        let mut facts = Facts::new(self.at, harness);
        facts.process = self.process.clone();
        facts.head = self.head.clone();
        facts.scanned = self.live.started.filter(|_| self.live.scanned);
        let mark = h.registration_mark(spawned.as_ref());
        facts.liveness = (!mark.is_null()).then_some(mark);
        facts.slow_tier = h.slow_mark().map(J::from);
        facts.groups = h.group_mark().map(J::from);
        facts.commit = status.commit;
        facts.unlisted = !h.listed;
        facts.holds = h
            .hold_mark(&status.hold_ids)
            .map_err(invalid)?
            .as_array()
            .cloned()
            .unwrap_or_default();
        let version = self
            .live
            .started
            .filter(|_| self.live.header.stopping().is_none())
            .map(|_| crate::VERSION);
        let ignored = squeal_policy::status::ignored_config(&self.loaded, version, crate::VERSION);
        let rules: Vec<_> = ignored.iter().map(|r| r.to_value()).collect();
        let data = object! {"v"=>1,"runtime"=>crate::VERSION,"at"=>self.at,"header"=>status.raw,"failures"=>status.failures,"ignoredConfig"=>rules};
        let config = ConfigView::decode(&data, "config").map_err(invalid)?;
        Ok((
            facts,
            Seed {
                key: key.clone(),
                at: self.at,
                data,
                header: status.header,
                known: status.known,
                config,
            },
        ))
    }
}

fn name(key: &Key) -> String {
    let c = key.identity();
    let digest = Sha256::digest(format!("{}\0{}", c.worktree_id, repos::slot(c)));
    format!("dev.hook-seed:{}", squeal_keys::digest::hex(&digest))
}
impl Seed {
    /// No client display command, primer, skill, environment or receipt is persisted.
    pub fn save(&self, tx: &Transaction<'_>, opened: &Opened) -> Result<()> {
        let pin = &opened.consumer;
        if opened.kept
            || pin.key() != &self.key
            || pin.registered_at() != self.at
            || !pin.current(tx)?
        {
            return Err(Error::InvalidQuery);
        }
        if pin.read(tx, Slot::RegistrationOwed)?.primer().is_none() {
            return Ok(());
        }
        let mut data = self.data.as_object().ok_or(Error::InvalidQuery)?.clone();
        let mut failures = self.data["failures"]
            .as_array()
            .ok_or(Error::InvalidQuery)?
            .clone();
        paths::annotate(tx, pin, &mut failures)?;
        data.insert("failures", failures);
        let raw = to_string(&object! {"generation"=>&pin.generation().0,"data"=>data});
        if raw.len() > MAX_BYTES {
            return Err(Error::InvalidQuery);
        }
        tx.execute(
            "INSERT INTO meta(key,value) VALUES(?,?)",
            (name(&self.key), raw),
        )?;
        Ok(())
    }
    pub fn render(
        &self,
        display: &header::Display<'_>,
        code: Option<&J>,
        lint: Option<&J>,
        max: usize,
    ) -> std::result::Result<J, header::RenderError> {
        let ignored = ignored_config_lines(&self.config, display.command, &crate::VERSION.into());
        header::Registration {
            header: &self.header,
            known: &self.known,
            worktree: &J::from(&self.key.identity().worktree_id),
            now: self.at as f64,
            code,
            lint,
            ignored_config: &ignored,
        }
        .render(display, max)
    }
}

pub struct Owed {
    pub seed: Seed,
    pub primer: bool,
    pub clear: Patch,
}
fn load(tx: &Transaction<'_>, pin: &Pin) -> Result<Option<Value>> {
    let raw: Option<String> = tx
        .query_row(
            "SELECT CASE WHEN length(CAST(value AS BLOB))<=? THEN value END FROM meta WHERE key=?",
            (MAX_BYTES as i64, name(pin.key())),
            |r| r.get(0),
        )
        .optional()?;
    raw.map(|s| parse(&s).map_err(invalid)).transpose()
}
/// A missing or mismatched seed on an unpaid debt is not a license to recompute it.
pub fn owed(tx: &Transaction<'_>, pin: &Pin) -> Result<Option<Owed>> {
    let debt = pin.read(tx, Slot::RegistrationOwed)?;
    let Some(primer) = debt.primer() else {
        return Ok(None);
    };
    let row = load(tx, pin)?.ok_or(Error::InvalidQuery)?;
    let data = &row["data"];
    if row["generation"] != pin.generation().0.as_str()
        || data["v"] != 1
        || data["runtime"] != crate::VERSION
        || data["at"] != pin.registered_at()
    {
        return Err(Error::InvalidQuery);
    }
    let seed = Seed {
        key: pin.key().clone(),
        at: pin.registered_at(),
        data: data.clone(),
        header: header::Header::decode(&data["header"], false).map_err(invalid)?,
        known: decode(data["failures"].as_array().ok_or(Error::InvalidQuery)?)?,
        config: ConfigView::decode(data, "config").map_err(invalid)?,
    };
    Ok(Some(Owed {
        seed,
        primer,
        clear: debt.clear(),
    }))
}
/// Same writer transaction as departure, replacement, or accepted debt clear.
pub fn forget(tx: &Transaction<'_>, pin: &Pin) -> Result<()> {
    if load(tx, pin)?.is_some_and(|r| r["generation"] == pin.generation().0.as_str()) {
        tx.execute("DELETE FROM meta WHERE key=?", [name(pin.key())])?;
    }
    Ok(())
}
