//! Stored classifications at registration. Never a source of live authority.
use super::*;
use squeal_json::{array, to_string};
use squeal_states::model::{Origin, Outcome};
use squeal_text::{detail::checks::Validity as DisplayValidity, views::TierHeader};

pub(super) struct Capture {
    pub header: Value,
    pub origins: Vec<Value>,
}

/// Separate from the historical Header. `Current` here means a recorded
/// match only, never an assertion about the files now on disk.
pub struct Recorded {
    pub header: Value,
    pub known: Vec<header::Failure>,
    /// In failure order. Unknown is not evidence that a result was local.
    pub origins: Vec<Option<Origin>>,
    pub(super) witness: Option<String>,
    pub(super) failures: String,
}

pub(super) fn origins(states: &WorktreeStates) -> Vec<Value> {
    states
        .notable
        .iter()
        .filter(|s| s.outcome == Outcome::Fail)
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
        TierHeader::decode(header, "recorded").map_err(invalid)?;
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
            failures: squeal_keys::digest::sha256_text(&to_string(&data["failures"])),
            header: header.clone(),
            known: decode(failures)?,
            origins: origins.iter().map(origin).collect::<Result<_>>()?,
        })
    }
}

// 164 will provide these directly on RecordedHeader. Do not construct a
// fresh Header to obtain the marks.
pub(super) fn marks(raw: &Value, facts: &mut Facts) -> Result<()> {
    let tiers = TierHeader::decode(raw, "recorded").map_err(invalid)?;
    facts.slow_tier = tiers.slow_tier.map(|t| {
        let l = t.lane;
        to_string(&array![
            l.test_files,
            l.current,
            l.pending,
            l.not_run,
            l.current_at,
            l.current_up_to
        ])
        .into()
    });
    facts.groups = tiers.group_tiers.map(|groups| {
        to_string(&Value::Array(
            groups
                .iter()
                .map(|g| array![&g.name, header::group_kind(&g.lane, g.requested)])
                .collect(),
        ))
        .into()
    });
    Ok(())
}
