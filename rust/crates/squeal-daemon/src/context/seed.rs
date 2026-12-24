//! The seed is history. An ensure, including one in a different process, cannot
//! turn a previously observed result into a current claim.
use super::*;
use crate::{consumers::Opened, test_news::within};
use sha2::{Digest, Sha256};
use squeal_json::to_string;
use squeal_text::detail::config::{ConfigView, ignored_config_lines};
use std::time::Instant;

const MAX_BYTES: usize = 1 << 20;
pub struct Seed {
    key: Key,
    at: i64,
    header: Value,
    capture: recorded::Capture,
    fingerprint: std::sync::Arc<states::FingerprintRules>,
    policy: [u8; 32],
    rules: Vec<Value>,
    by: Option<Instant>,
}

/// Only an opened seed has attribution for the consumer's actual registration.
pub struct Registration {
    pub(super) pin: Pin,
    at: i64,
    pub header: header::Header,
    pub known: Vec<header::Failure>,
    config: ConfigView,
    recorded: Option<Recorded>,
}

impl External {
    /// Call immediately before consumers::open, repeat_owed or open_at_stop.
    pub fn read(&self, tx: &Transaction<'_>, key: &Key, harness: Harness) -> Result<(Facts, Seed)> {
        let status = self.project(tx, key, None, Basis::Registration)?;
        let capture = status.capture.ok_or(Error::InvalidQuery)?;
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
        recorded::marks(&capture.header, &mut facts)?;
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
            .version
            .as_deref()
            .filter(|_| self.live.header.stopping().is_none());
        let ignored = squeal_policy::status::ignored_config(&self.loaded, version, crate::VERSION);
        let rules: Vec<_> = ignored.iter().map(|r| r.to_value()).collect();
        Ok((
            facts,
            Seed {
                key: key.clone(),
                at: self.at,
                header: status.raw,
                capture,
                fingerprint: self.rules.clone(),
                policy: confirmation::policy(self),
                rules,
                by: None,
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
    /// Save what is recorded without its proof when `by` comes first. The proof
    /// reads every check again, 0.4 s for 46,000 of them and three times that
    /// from a cold disk. A hook that ended meanwhile tells nothing (032-604).
    pub(crate) fn by(self, by: Option<Instant>) -> Self {
        Self { by, ..self }
    }

    fn has_debt(&self, tx: &Transaction<'_>, opened: &Opened) -> Result<bool> {
        let pin = &opened.consumer;
        if opened.kept
            || pin.key() != &self.key
            || pin.registered_at() != self.at
            || !pin.current(tx)?
        {
            return Err(Error::InvalidQuery);
        }
        Ok(pin.read(tx, Slot::RegistrationOwed)?.primer().is_some())
    }

    fn record(&self, tx: &Transaction<'_>, pin: &Pin) -> Result<String> {
        let proven = within(self.by, || self.proven(tx, pin))?;
        let short = proven.is_none();
        let (failures, witness) = match proven {
            Some(proven) => proven,
            None => (self.plain(tx, pin)?, None),
        };
        let data = object! {
            "witness"=>witness, "short"=>short,
            "v"=>2, "runtime"=>crate::VERSION, "at"=>self.at,
            "recorded"=>self.capture.header.clone(), "origins"=>recorded::origins(&self.capture.failures),
            "header"=>self.header.clone(), "failures"=>failures, "ignoredConfig"=>self.rules.clone()
        };
        let raw = to_string(&object! {"generation"=>&pin.generation().0,"data"=>data});
        if raw.len() > MAX_BYTES {
            return Err(Error::InvalidQuery);
        }
        Ok(raw)
    }

    fn proven(&self, tx: &Transaction<'_>, pin: &Pin) -> Result<(Vec<Value>, Option<String>)> {
        let read = crate::test_news::read(tx, pin, self.at, None)?;
        let known = self.capture.failures.iter();
        let failures = producer::annotate(tx, pin, &read, known, &self.fingerprint)?;
        let tests = read.registration_digest(pin, false);
        let witness = confirmation::witness(tx, pin, self.policy, tests)?;
        Ok((failures, witness))
    }

    /// The recorded failures alone, without who else has or had them.
    fn plain(&self, tx: &Transaction<'_>, pin: &Pin) -> Result<Vec<Value>> {
        let revision = self.header["revision"]
            .as_i64()
            .ok_or(Error::InvalidQuery)?;
        let known = self.capture.failures.iter();
        let mut failures: Vec<_> = known
            .map(|state| Value::Object(states::known_failure(state, revision)))
            .collect();
        paths::annotate(tx, pin, &mut failures)?;
        Ok(failures)
    }

    /// In the same transaction as a missing main's open at Stop. Capture
    /// the bounded, annotated history without creating persistent debt.
    pub fn capture_at_stop(&self, tx: &Transaction<'_>, opened: &Opened) -> Result<Registration> {
        if self.has_debt(tx, opened)? {
            return Err(Error::InvalidQuery);
        }
        let pin = &opened.consumer;
        let raw = self.record(tx, pin)?;
        registration(pin, &parse(&raw).map_err(invalid)?)
    }

    /// No client display command, primer, skill, environment or receipt is persisted.
    pub fn save(&self, tx: &Transaction<'_>, opened: &Opened) -> Result<()> {
        if !self.has_debt(tx, opened)? {
            return Ok(());
        }
        let raw = self.record(tx, &opened.consumer)?;
        tx.execute(
            "INSERT INTO meta(key,value) VALUES(?,?)",
            (name(&self.key), raw),
        )?;
        Ok(())
    }
}

impl Registration {
    /// Legacy v1 saved only demoted data. Never infer its prior classifications.
    pub fn recorded(&self) -> Option<&Recorded> {
        self.recorded.as_ref()
    }

    pub fn at(&self) -> i64 {
        self.at
    }
    pub fn worktree(&self) -> &str {
        &self.pin.key().identity().worktree_id
    }
    pub fn ignored_config(&self, command: &J) -> Vec<J> {
        ignored_config_lines(&self.config, command, &crate::VERSION.into())
    }

    pub fn render(
        &self,
        display: &header::Display<'_>,
        code: Option<&J>,
        lint: Option<&J>,
        max: usize,
    ) -> std::result::Result<J, header::RenderError> {
        self.with_lines(display, code, lint, |r| r.render(display, max))
    }

    pub fn render_complete(
        &self,
        display: &header::Display<'_>,
        code: Option<&J>,
        lint: Option<&J>,
        max: usize,
    ) -> std::result::Result<J, header::RenderError> {
        self.with_lines(display, code, lint, |r| r.render_complete(display, max))
    }

    fn with_lines<T>(
        &self,
        display: &header::Display<'_>,
        code: Option<&J>,
        lint: Option<&J>,
        render: impl FnOnce(header::Registration<'_>) -> T,
    ) -> T {
        let ignored = self.ignored_config(display.command);
        render(header::Registration {
            header: &self.header,
            known: &self.known,
            worktree: &J::from(self.worktree()),
            now: self.at as f64,
            code,
            lint,
            ignored_config: &ignored,
        })
    }
}

pub struct Owed {
    pub seed: Registration,
    pub primer: bool,
    pub clear: Patch,
}
impl Registration {
    /// Compare the exact bounded, unpaid record after projecting a header.
    pub(crate) fn saved_digest(tx: &Transaction<'_>, pin: &Pin) -> Result<String> {
        raw_seed(tx, pin)?
            .as_deref()
            .map(squeal_keys::digest::sha256_text)
            .ok_or(Error::QueryReturnedNoRows)
    }
}

fn raw_seed(tx: &Transaction<'_>, pin: &Pin) -> Result<Option<String>> {
    let raw: Option<String> = tx
        .query_row(
            "SELECT CASE WHEN length(CAST(value AS BLOB))<=? THEN value END FROM meta WHERE key=?",
            (MAX_BYTES as i64, name(pin.key())),
            |r| r.get(0),
        )
        .optional()?;
    Ok(raw)
}
fn load(tx: &Transaction<'_>, pin: &Pin) -> Result<Option<Value>> {
    raw_seed(tx, pin)?
        .map(|s| parse(&s).map_err(invalid))
        .transpose()
}
/// A missing or mismatched seed on an unpaid debt is not a license to recompute it.
pub fn owed(tx: &Transaction<'_>, pin: &Pin) -> Result<Option<Owed>> {
    let debt = pin.read(tx, Slot::RegistrationOwed)?;
    let Some(primer) = debt.primer() else {
        return Ok(None);
    };
    let row = load(tx, pin)?.ok_or(Error::InvalidQuery)?;
    Ok(Some(Owed {
        seed: registration(pin, &row)?,
        primer,
        clear: debt.clear(),
    }))
}

fn registration(pin: &Pin, row: &Value) -> Result<Registration> {
    let data = &row["data"];
    if row["generation"] != pin.generation().0.as_str()
        || data["runtime"] != crate::VERSION
        || data["at"] != pin.registered_at()
    {
        return Err(Error::InvalidQuery);
    }
    let failures = data["failures"].as_array().ok_or(Error::InvalidQuery)?;
    let mut known = decode(failures)?;
    let recorded = match data["v"].as_i64() {
        Some(1) => None,
        Some(2) => Some(Recorded::decode(data, failures)?),
        _ => return Err(Error::InvalidQuery),
    };
    recorded::demote(&mut known);
    Ok(Registration {
        pin: pin.clone(),
        at: pin.registered_at(),
        header: header::Header::decode(&data["header"], false).map_err(invalid)?,
        known,
        recorded,
        config: ConfigView::decode(data, "config").map_err(invalid)?,
    })
}
/// Same writer transaction as departure, replacement, or accepted debt clear.
pub fn forget(tx: &Transaction<'_>, pin: &Pin) -> Result<()> {
    if load(tx, pin)?.is_some_and(|r| r["generation"] == pin.generation().0.as_str()) {
        tx.execute("DELETE FROM meta WHERE key=?", [name(pin.key())])?;
    }
    Ok(())
}
