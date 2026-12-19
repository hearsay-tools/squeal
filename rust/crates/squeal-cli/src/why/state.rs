//! Match a known state to the exact result it names, including inherited timing evidence.
use super::*;
use squeal_keys::volatile::{TempRoots, VtPattern};
use squeal_states::model::{KnownState, Location, Origin, Outcome, Phase, Validity};

pub(super) fn rules() -> FingerprintRules {
    let tmp = std::env::temp_dir();
    let real = tmp.canonicalize().unwrap_or_else(|_| tmp.clone());
    FingerprintRules {
        roots: TempRoots::new(&[
            tmp.to_string_lossy().into_owned(),
            real.to_string_lossy().into_owned(),
            "/tmp".into(),
        ]),
        vt: VtPattern::Node24_21,
    }
}
pub(super) fn source(id: &str, state: &Value) -> String {
    let origin = &state["origin"];
    match str_of(&origin["kind"]) {
        "inherited" => str_of(&origin["worktreeId"]).into(),
        "imported" => format!("import:{}", str_of(&origin["importId"])),
        _ => id.into(),
    }
}
impl Context<'_, '_> {
    pub(super) fn state(&self, c: &CheckId, n: Option<i64>) -> Read<Value> {
        let rows = self.s.select(
            "known_states",
            &[
                "outcome",
                "validity",
                "pending_phase",
                "observed_at",
                "commit_sha",
                "origin_kind",
                "origin_worktree",
                "origin_commit",
                "duration_ms",
                "location_path",
                "location_line",
                "location_column",
                "summary",
                "fingerprint",
            ],
            "WHERE worktree_id=? AND check_id=?",
            (self.id, n),
        )?;
        let Some(row) = rows.first() else {
            return Ok(Value::Null);
        };
        let f = |k| field(row, k);
        let origin = match f("origin_kind").as_str() {
            Some("own") => object! {"kind" => "own"},
            Some("inherited") => {
                object! {"kind" => "inherited","worktreeId" => f("origin_worktree"),"commit" => f("origin_commit")}
            }
            None if let Some(id) = str_of(&f("origin_worktree")).strip_prefix("import:") => {
                object! {"kind" => "imported","importId" => id,"commit" => f("origin_commit")}
            }
            _ => Value::Null,
        };
        Ok(object! {
            "worktreeId" => self.id,
            "check" => c.json(),
            "outcome" => f("outcome"),
            "validity" => f("validity"),
            "pendingPhase" => f("pending_phase"),
            "observedAt" => f("observed_at"),
            "commit" => f("commit_sha"),
            "origin" => origin,
            "durationMs" => f("duration_ms"),
            "location" => location(row),
            "summary" => f("summary"),
            "fingerprint" => f("fingerprint")
        })
    }
    pub(super) fn history(&self, c: &CheckId, n: Option<i64>) -> Read<Vec<Value>> {
        let rows = self.s.select(
            "transitions",
            &[
                "kind",
                "from_outcome",
                "to_outcome",
                "from_fingerprint",
                "to_fingerprint",
                "revision",
                "at",
            ],
            "WHERE worktree_id=? AND check_id=? ORDER BY id",
            (self.id, n),
        )?;
        Ok(rows
            .iter()
            .map(|r| {
                let f = |k| field(r, k);
                object! {
                    "worktreeId" => self.id,
                    "check" => c.json(),
                    "kind" => f("kind"),
                    "from" => f("from_outcome"),
                    "to" => f("to_outcome"),
                    "fromFingerprint" => f("from_fingerprint"),
                    "toFingerprint" => f("to_fingerprint"),
                    "revision" => f("revision"),
                    "at" => f("at")
                }
            })
            .collect())
    }
    pub(super) fn shown(
        &self,
        state: &Value,
        all: &[ResultRow],
        held: Option<usize>,
        key: Option<&str>,
        rules: &FingerprintRules,
    ) -> Read<Option<usize>> {
        if state.is_null() {
            return Ok(held);
        }
        if state["origin"].is_null() {
            return Ok(None);
        }
        let observed = state["observedAt"].as_i64();
        let since = match observed {
            Some(0) => repos::worktree(self.s, self.id)?.map(|w| w.registered_at),
            Some(n) => repos::revision(self.s, self.id, n)?.map(|r| r.created_at),
            None => None,
        };
        let source = source(self.id, state);
        let mut named = all.iter().enumerate().filter(|(_, r)| {
            (state["validity"] != "current" || key.is_none() || key == Some(r.key.as_str()))
                && r.outcome.as_str() == str_of(&state["outcome"])
                && r.commit.as_deref() == state["commit"].as_str()
                && r.worktree_id == source
                && (if state["origin"]["kind"] == "own" {
                    Some(r.revision) == observed
                } else {
                    since.is_some_and(|t| r.recorded_at <= t)
                })
                && rules.same(rules.of(r).as_ref(), state["fingerprint"].as_str())
        });
        let first = named.next().map(|(i, _)| i);
        Ok(first.filter(|_| named.next().is_none()))
    }
    pub(super) fn recorded(
        &self,
        c: &CheckId,
        v: &Value,
        revision: i64,
        rules: &FingerprintRules,
    ) -> Read<Option<Value>> {
        if v["outcome"] != "fail" {
            return Ok(None);
        }
        let text = |k: &str| v[k].as_str().map(String::from);
        let o = &v["origin"];
        let commit = o["commit"].as_str().map(String::from);
        let origin = match str_of(&o["kind"]) {
            "own" => Some(Origin::Own),
            "inherited" => Some(Origin::Inherited {
                worktree_id: str_of(&o["worktreeId"]).into(),
                commit,
            }),
            "imported" => Some(Origin::Imported {
                import_id: str_of(&o["importId"]).into(),
                commit,
            }),
            _ => None,
        };
        let Some(validity) = Validity::of(str_of(&v["validity"])) else {
            return Ok(None);
        };
        let known = KnownState {
            check: c.clone(),
            outcome: Outcome::Fail,
            validity,
            pending_phase: Phase::of(str_of(&v["pendingPhase"])),
            observed_at: v["observedAt"].as_i64(),
            commit: text("commit"),
            origin,
            duration_ms: v["durationMs"].as_i64(),
            location: Location::from_json(&v["location"]),
            summary: text("summary"),
            fingerprint: text("fingerprint"),
        };
        let facts = squeal_states::known_failures(self.s, self.id, &[known], revision, rules)?;
        Ok(facts.first().and_then(|f| f.json.get("recorded")).cloned())
    }
}
