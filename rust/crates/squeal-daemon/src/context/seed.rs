//! The seed is history. An ensure, including one in a different process, cannot
//! turn a previously observed result into a current claim.
use super::runners::Runners;
use super::*;
use crate::{consumers::Opened, test_news::within};
use sha2::{Digest, Sha256};
use squeal_json::{Object, to_string};
use squeal_keys::digest::sha256_text;
use squeal_states::model::KnownState;
use squeal_text::{
    detail::config::{ConfigView, ignored_config_lines},
    js,
    words::plural,
};
use std::time::Instant;

/// Of the saved record. Its failures are bounded below, its header in `bounds`.
const MAX_BYTES: usize = 1 << 20;
/// More failures than one start can name in its 10,000 characters. Its text
/// counts the rest (032-665).
const NAMED: usize = 200;
/// Of their JSON. A test's name has no limit.
const NAMED_BYTES: usize = 256 << 10;

/// Worktrees whose starts keep one failure alone.
#[cfg(test)]
pub(crate) static FEW: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(vec![]);

pub(super) fn named(_worktree: &str) -> usize {
    #[cfg(test)]
    if FEW.lock().unwrap().iter().any(|id| id == _worktree) {
        return 1;
    }
    NAMED
}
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
    /// Known failures that the record only counts.
    pub more: header::More,
    config: ConfigView,
    /// Ignored settings too long to keep, counted only.
    settings: i64,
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
        facts.engine = self.live.started;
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
        if h.names_failed() {
            let runners = Runners::read(&status.raw["failedRunners"], &Value::Null);
            facts.holds.extend(runners.marks);
        }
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
    seed_key(&c.worktree_id, &repos::slot(c))
}
/// Of one session's saved read, by its slot.
pub(crate) fn seed_key(worktree: &str, slot: &str) -> String {
    let digest = Sha256::digest(format!("{worktree}\0{slot}"));
    format!("dev.hook-seed:{}", squeal_keys::digest::hex(&digest))
}

struct Proof {
    witness: Option<String>,
    /// Of the failures that it keeps. The witness is of all of them.
    failures: String,
}

/// More paths than a line names. A checkout can change every file.
const PATHS: usize = 50;
/// A list this long, such as the groups of a large configuration, never fits
/// the 10,000 characters of a start, which would then say nothing.
const FIELD_BYTES: usize = 32 << 10;

fn fits(value: &Value) -> bool {
    to_string(value).len() <= FIELD_BYTES
}

/// The header with its lists cut to what its text can say of them. The names
/// of its fields are fixed, so this bounds the header.
pub(super) fn bounded(header: &Value) -> Value {
    let Some(fields) = header.as_object() else {
        return header.clone();
    };
    let mut out = fields.clone();
    let paths = |name| fields.get(name).and_then(Value::as_array);
    if let Some(changed) = paths("changedPaths").filter(|p| p.len() > PATHS) {
        let named = &changed[..PATHS];
        out.insert("changedPathsMore", (changed.len() - PATHS) as i64);
        out.insert("changedPaths", named.to_vec());
        let ignored = paths("ignoredPaths").into_iter().flatten();
        let ignored: Vec<_> = ignored.filter(|p| named.contains(p)).cloned().collect();
        out.insert("ignoredPaths", ignored);
    }
    if let Some(groups) = paths("groupTiers") {
        let groups = groups.iter().map(|g| match g {
            // Without its paths, its line counts them.
            Value::Object(g) if many(g.get("pendingOutside")) => {
                let mut counted = Object::new();
                for (k, v) in g.iter().filter(|(k, _)| *k != "pendingOutside") {
                    counted.insert(k.clone(), v.clone());
                }
                Value::Object(counted)
            }
            g => g.clone(),
        });
        out.insert("groupTiers", groups.collect::<Vec<_>>());
    }
    let mut kept = Object::new();
    for (k, v) in out.iter().filter(|(_, v)| fits(v)) {
        kept.insert(k.clone(), v.clone());
    }
    let left = out.iter().count() - kept.iter().count();
    if left > 0 {
        kept.insert("leftOut", left as i64);
    }
    Value::Object(kept)
}

fn many(paths: Option<&Value>) -> bool {
    paths
        .and_then(Value::as_array)
        .is_some_and(|p| p.len() > PATHS)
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
        let newest = newest::Newest::read(tx, &self.key.identity().worktree_id)?;
        let known = newest.first(&self.capture.failures);
        let proven = within(self.by, || self.proven(tx, pin, &newest))?;
        let short = proven.is_none();
        let (mut failures, proof) = match proven {
            Some((failures, proof)) => (failures, Some(proof)),
            None => (self.plain(tx, pin, &known)?, None),
        };
        let mut left = NAMED_BYTES;
        let named = failures.iter().take_while(|f| {
            let fits = left.checked_sub(to_string(f).len());
            left = fits.unwrap_or(0);
            fits.is_some()
        });
        let named = named.count();
        failures.truncate(named);
        let (named, rest) = known.split_at(named);
        let rules = Some(Value::Array(self.rules.clone())).filter(fits);
        let settings = rules.is_none().then_some(self.rules.len() as i64);
        let data = object! {
            "witness"=>proof.as_ref().and_then(|p| p.witness.clone()),
            "proof"=>proof.map(|p| p.failures), "short"=>short,
            "v"=>3, "runtime"=>crate::VERSION, "at"=>self.at,
            "recorded"=>bounded(&self.capture.header), "origins"=>recorded::origins(named),
            "header"=>bounded(&self.header), "failures"=>failures,
            "more"=>recorded::more(rest).to_value(), "ignoredConfig"=>rules.unwrap_or_else(|| Value::Array(vec![])),
            "ignoredConfigMore"=>settings,
        };
        let raw = to_string(&object! {"generation"=>&pin.generation().0,"data"=>data});
        if raw.len() > MAX_BYTES {
            let why = format!(
                "the record of a start has {} bytes, over {MAX_BYTES}",
                raw.len()
            );
            return Err(Error::ToSqlConversionFailure(why.into()));
        }
        Ok(raw)
    }

    fn proven(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        newest: &newest::Newest,
    ) -> Result<(Vec<Value>, Proof)> {
        let read = crate::test_news::read(tx, pin, self.at, None)?;
        let known = self.capture.failures.iter();
        let failures = producer::annotate(tx, pin, &read, known, &self.fingerprint, newest)?;
        let tests = read.registration_digest(pin, false);
        let witness = confirmation::witness(tx, pin, self.policy, tests)?;
        let all = Value::Array(failures);
        let failures = sha256_text(&to_string(&all));
        let Value::Array(known) = all else {
            unreachable!("made above");
        };
        Ok((known, Proof { witness, failures }))
    }

    /// The recorded failures alone, without who else has or had them.
    fn plain(&self, tx: &Transaction<'_>, pin: &Pin, known: &[&KnownState]) -> Result<Vec<Value>> {
        let revision = self.header["revision"]
            .as_i64()
            .ok_or(Error::InvalidQuery)?;
        let known = known.iter().take(named(&self.key.identity().worktree_id));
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
        let mut lines = ignored_config_lines(&self.config, command, &crate::VERSION.into());
        if self.settings > 0 {
            lines.push(js![
                "Not shown, too long: ",
                plural(self.settings as f64, "ignored setting"),
                " of squeal.config.json. `",
                command,
                " status` lists them."
            ]);
        }
        lines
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
            more: self.more,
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
        Some(2 | 3) => Some(Recorded::decode(data, failures)?),
        _ => return Err(Error::InvalidQuery),
    };
    recorded::demote(&mut known);
    let more = recorded.as_ref().map_or_else(Default::default, |r| r.more);
    Ok(Registration {
        pin: pin.clone(),
        at: pin.registered_at(),
        header: header::Header::decode(&data["header"], false).map_err(invalid)?,
        known,
        more: more.historical(),
        recorded,
        config: ConfigView::decode(data, "config").map_err(invalid)?,
        settings: data["ignoredConfigMore"].as_i64().unwrap_or(0),
    })
}
/// Same writer transaction as departure, replacement, or accepted debt clear.
pub fn forget(tx: &Transaction<'_>, pin: &Pin) -> Result<()> {
    if load(tx, pin)?.is_some_and(|r| r["generation"] == pin.generation().0.as_str()) {
        tx.execute("DELETE FROM meta WHERE key=?", [name(pin.key())])?;
    }
    Ok(())
}
