//! A lane note can enrich direct evidence but cannot stand in for the cause
//! of a selected file. A healthy summary heals only that remote's outage.
use squeal_json::Value;
use squeal_remote::summary::{RemoteState, summary_facts};
use squeal_text::work::standing::{Outage, outage_of};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteOutage {
    pub remote: String,
    pub state: RemoteState,
    pub reason: Option<String>,
    pub since: Option<String>,
    pub next_check: Option<(String, bool)>,
}
pub struct FileOutage {
    pub outage: RemoteOutage,
    pub now: Option<RemoteState>,
}
fn down(state: RemoteState) -> bool {
    matches!(
        state,
        RemoteState::Refused | RemoteState::Unreachable | RemoteState::NotConnected
    )
}
fn same(a: &str, b: &str) -> bool {
    let suffix = |a: &str, b: &str| a.strip_suffix(b).is_some_and(|s| s.ends_with(' '));
    a == b || suffix(a, b) || suffix(b, a)
}
fn direct(v: &Value) -> Option<RemoteOutage> {
    if v["kind"] == "several" {
        return v["reasons"].as_array()?.iter().find_map(direct);
    }
    let state = match outage_of(v, "notRun").ok()? {
        Outage::None => return None,
        Outage::Unreachable => RemoteState::Unreachable,
        Outage::Refused => RemoteState::Refused,
        Outage::NotConnected => RemoteState::NotConnected,
    };
    let since = if state == RemoteState::Unreachable && v["kind"] == "not-planned" {
        v["since"].as_str().map(Into::into)
    } else {
        None
    };
    Some(RemoteOutage {
        remote: v["remote"].as_str()?.into(),
        state,
        reason: v["why"].as_str().map(Into::into),
        since,
        next_check: None,
    })
}
fn summary(snapshot: &Value) -> Option<RemoteOutage> {
    let facts = summary_facts(snapshot["remote"].as_str()?);
    Some(RemoteOutage {
        remote: facts.remote?.into(),
        state: facts.state?,
        reason: facts.reason.map(Into::into),
        since: None,
        next_check: facts.next_check.map(|c| (c.at.to_owned(), c.force)),
    })
}

// A matching lane with no outage means the files run here (`whenLost: local`).
fn lane(note: &Value) -> Option<(&str, Option<RemoteOutage>)> {
    let topic = note["topic"].as_str()?;
    if topic != "remote-lane" && !topic.starts_with("remote-lane:") {
        return None;
    }
    let text = note["text"].as_str()?;
    if text.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    let (remote, text) = text.strip_prefix("remote ")?.split_once(' ')?;
    if remote.is_empty() || remote.contains(char::is_whitespace) {
        return None;
    }
    let (state, since, why, then) = if let Some(rest) = text.strip_prefix("refused: ") {
        let (why, then) = rest.rsplit_once("; ")?;
        (RemoteState::Refused, None, why, then)
    } else {
        let (since, rest) = text.strip_prefix("unreachable since ")?.split_once(" (")?;
        if since.is_empty() || since.contains(char::is_whitespace) {
            return None;
        }
        let (why, then) = rest.rsplit_once("); ")?;
        (RemoteState::Unreachable, Some(since.into()), why, then)
    };
    if then.is_empty() {
        return None;
    }
    let outage = (then != "running here").then(|| RemoteOutage {
        remote: remote.into(),
        state,
        since,
        reason: Some(why.into()),
        next_check: None,
    });
    Some((remote, outage))
}

pub fn snapshot_outage(
    snapshot: &Value,
    reasons: &[&Value],
    unlisted: bool,
) -> Option<RemoteOutage> {
    let direct = reasons
        .iter()
        .copied()
        .chain(snapshot.get("listingFailedNotRun"))
        .find_map(direct);
    let Some(line) = snapshot["remote"].as_str() else {
        return direct;
    };
    let current = summary(snapshot)?;
    if !down(current.state) {
        return direct.filter(|o| !same(&current.remote, &o.remote));
    }
    let notes = snapshot["daemonNotes"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let lanes: Vec<_> = notes.iter().filter_map(lane).collect();
    let listings: Vec<_> = notes
        .iter()
        .filter(|n| {
            n["text"]
                .as_str()
                .is_some_and(|s| s.starts_with("runner testFiles failed: "))
        })
        .filter_map(|n| direct_reason(n))
        .collect();
    let mut found = if let Some(o) = direct {
        o
    } else {
        if !unlisted {
            return None;
        }
        let lane = lanes
            .iter()
            .rev()
            .find(|(name, _)| same(name, &current.remote));
        if matches!(lane, Some((_, None))) {
            return None;
        }
        lane.filter(|_| summary_facts(line).planning_remote)
            .and_then(|(_, o)| o.as_ref())
            .or_else(|| {
                listings
                    .iter()
                    .rev()
                    .find(|o| same(&o.remote, &current.remote))
            })?
            .clone()
    };
    let from_lanes = lanes.iter().rev().filter_map(|(_, o)| o.as_ref());
    for other in listings.iter().rev().chain(from_lanes).chain([&current]) {
        if !same(&found.remote, &other.remote) {
            continue;
        }
        found.reason = found.reason.or_else(|| other.reason.clone());
        found.since = found.since.or_else(|| other.since.clone());
        if found.state == RemoteState::Refused {
            found.next_check = found.next_check.or_else(|| other.next_check.clone());
        }
    }
    Some(found)
}
fn direct_reason(note: &Value) -> Option<RemoteOutage> {
    direct(&note["notRun"])
}

pub fn file_outage(snapshot: &Value, reason: &Value) -> Option<FileOutage> {
    let original = direct(reason)?;
    if let Some(outage) = snapshot_outage(snapshot, &[reason], false) {
        return Some(FileOutage { outage, now: None });
    }
    Some(FileOutage {
        outage: original,
        now: summary(snapshot).map(|s| s.state).filter(|s| !down(*s)),
    })
}

fn held_reasons<'a>(snapshot: &'a Value, files: &'a [Value]) -> Vec<&'a Value> {
    let listed = snapshot["unknownTestFiles"]["files"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    files
        .iter()
        .filter(|f| f["state"] != "current")
        .filter_map(|f| {
            if let Some(r) = f["unknown"].get("notRun").filter(|r| !r.is_null()) {
                return Some(r);
            }
            let file = &f["testFile"];
            listed
                .iter()
                .rev()
                .find(|u| {
                    u["testFile"]["path"] == file["path"]
                        && u["testFile"]["project"] == file["project"]
                })?
                .get("notRun")
        })
        .collect()
}
pub fn wait_outage(snapshot: &Value, files: &[Value]) -> Option<RemoteOutage> {
    let unlisted = snapshot["testFilesListed"].as_bool() == Some(false);
    if !unlisted && files.iter().all(|f| f["state"] == "current") {
        return None;
    }
    snapshot_outage(snapshot, &held_reasons(snapshot, files), unlisted)
}
pub(super) fn healed(snapshot: &Value, files: &[Value]) -> Option<(RemoteOutage, RemoteState)> {
    let now = summary(snapshot).filter(|o| !down(o.state))?;
    let lost = held_reasons(snapshot, files)
        .into_iter()
        .filter_map(direct)
        .find(|o| same(&now.remote, &o.remote))?;
    Some((lost, now.state))
}
