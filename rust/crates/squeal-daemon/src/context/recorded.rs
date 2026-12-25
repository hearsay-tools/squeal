//! Stored classifications at registration. Never a source of live authority.
use super::*;
use squeal_json::{array, to_string};
use squeal_states::model::{KnownState, Origin, Outcome};
use squeal_text::detail::checks::Validity as DisplayValidity;

pub(super) struct Capture {
    pub header: Value,
    pub failures: Vec<KnownState>,
}

/// Separate from the historical Header. `Current` here means a recorded
/// match only, never an assertion about the files now on disk.
pub struct Recorded {
    pub header: Value,
    pub known: Vec<header::Failure>,
    /// Failures after `known`, counted by their recorded validity.
    pub more: header::More,
    /// In failure order. Unknown is not evidence that a result was local.
    pub origins: Vec<Option<Origin>>,
    pub(super) witness: Option<String>,
    /// There was no time for the proof (032-604). Say so.
    pub short: bool,
    pub(super) failures: String,
}

pub(super) fn failures(states: &WorktreeStates) -> impl Iterator<Item = &KnownState> {
    states.notable.iter().filter(|s| s.outcome == Outcome::Fail)
}

pub(super) fn origins(failures: &[&KnownState]) -> Vec<Value> {
    failures
        .iter()
        .map(|s| match &s.origin {
            None => Value::Null,
            Some(Origin::Own) => "own".into(),
            Some(Origin::Inherited {
                worktree_id,
                commit,
            }) => array!["inherited", worktree_id, commit.as_ref()],
            Some(Origin::Imported { import_id, commit }) => {
                array!["imported", import_id, commit.as_ref()]
            }
        })
        .collect()
}

fn origin(v: &Value) -> Result<Option<Origin>> {
    if v.is_null() {
        return Ok(None);
    }
    if *v == "own" {
        return Ok(Some(Origin::Own));
    }
    let Some([kind, id, commit]) = v.as_array().map(Vec::as_slice) else {
        return Err(Error::InvalidQuery);
    };
    let id = id.as_str().ok_or(Error::InvalidQuery)?.to_owned();
    let commit = match commit {
        Value::Null => None,
        c => Some(c.as_str().ok_or(Error::InvalidQuery)?.to_owned()),
    };
    Ok(Some(match kind.as_str() {
        Some("inherited") => Origin::Inherited {
            worktree_id: id,
            commit,
        },
        Some("imported") => Origin::Imported {
            import_id: id,
            commit,
        },
        _ => return Err(Error::InvalidQuery),
    }))
}

/// The failures that the record does not keep.
pub(super) fn more(rest: &[&KnownState]) -> header::More {
    use squeal_states::model::{Kind, Validity as V};
    header::More::count(rest.iter().map(|s| {
        let kind = match s.check.kind {
            Kind::Test => 0,
            Kind::File => 1,
            Kind::Setup => 2,
        };
        let validity = match s.validity {
            V::Current => DisplayValidity::Current,
            V::Pending => DisplayValidity::Pending,
            V::Stale => DisplayValidity::Stale,
            V::Unknown => DisplayValidity::Unknown,
        };
        (kind, validity)
    }))
}

pub(super) fn demote(known: &mut [header::Failure]) {
    for f in known {
        if f.validity == DisplayValidity::Current {
            f.validity = DisplayValidity::Stale;
        }
    }
}

impl Recorded {
    /// False for any claim missing its local whole-file witness. No live
    /// authority even when true: an unseen edit can leave all SQL identical.
    pub fn witnessed(&self) -> bool {
        self.witness.is_some()
    }

    pub(super) fn decode(data: &Value, failures: &[Value]) -> Result<Self> {
        let header = &data["recorded"];
        let origins = data["origins"].as_array().ok_or(Error::InvalidQuery)?;
        if origins.len() != failures.len() || header["revision"] != data["header"]["revision"] {
            return Err(Error::InvalidQuery);
        }
        header::RecordedHeader::decode(header).map_err(invalid)?;
        let witness = match data.get("witness") {
            Some(Value::Null) => None,
            Some(v) => Some(
                v.as_str()
                    .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                    .ok_or(Error::InvalidQuery)?
                    .to_owned(),
            ),
            _ => return Err(Error::InvalidQuery),
        };
        Ok(Self {
            witness,
            short: matches!(data.get("short"), Some(Value::Bool(true))),
            failures: match data.get("proof") {
                Some(proof) => proof.as_str().unwrap_or_default().to_owned(),
                None => squeal_keys::digest::sha256_text(&to_string(&data["failures"])),
            },
            more: match data.get("more") {
                Some(more) => header::More::decode(more, "more").map_err(invalid)?,
                None => header::More::default(),
            },
            header: header.clone(),
            known: decode(failures)?,
            origins: origins.iter().map(origin).collect::<Result<_>>()?,
        })
    }
}

pub(super) fn marks(raw: &Value, facts: &mut Facts) -> Result<()> {
    let h = header::RecordedHeader::decode(raw).map_err(invalid)?;
    facts.slow_tier = h.slow_mark().map(Into::into);
    facts.groups = h.group_mark().map(Into::into);
    Ok(())
}
