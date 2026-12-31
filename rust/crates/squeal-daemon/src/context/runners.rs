//! A runner that stopped listing is told to a session once, as a hold is
//! (032-1276). Its files only lose their keys, which is news of no test. The
//! marks lie in the slot of the holds, so no hook reads another one.
use super::*;
use header::Changes;
use squeal_text::{js, words::plural};

const CAUSE: &str = "runner";
const REFUSED: &str = "remote refused";
/// More are only counted.
const NAMED: usize = 3;

/// The runners that fail now, against what this session has heard.
pub(super) struct Runners {
    /// The other marks of the slot.
    pub holds: Value,
    pub marks: Vec<Value>,
    untold: Vec<J>,
    pub changed: bool,
}

/// Whether a mark is of a runner, not of a hold.
pub(crate) fn marked(mark: &Value) -> bool {
    mark["ended"]["cause"] == CAUSE
}

pub(crate) fn untold(tx: &Transaction<'_>, pin: &Pin, header: &Value) -> Result<bool> {
    let failed = &header["failedRunners"];
    Ok(!failed.is_null() && Runners::read(failed, &slot(tx, pin, Slot::Holds)?).untold())
}

/// What is told again once it differs, without what moves by itself. A remote
/// is tried again every few minutes, with other times, machines and counts: only
/// that it refuses is new. One that has not answered yet has no cause.
fn cause(reason: &str) -> Option<String> {
    if reason.contains("not planned here") {
        let state = if reason.contains(" refused: ") {
            REFUSED
        } else {
            "remote"
        };
        return (!reason.contains(" not connected (")).then(|| state.into());
    }
    // An install under way lacks one package after the other.
    let module = reason.split("Cannot find module '").nth(1);
    if reason.contains("Cannot find package '")
        || reason.starts_with("the packages of this worktree cannot be read")
        || module.is_some_and(|m| m.split('\'').next().unwrap().contains("node_modules/"))
    {
        return Some("packages".into());
    }
    // `invalidate #2 timed out`, and then the first call of the next host.
    let late = reason.split_once(" timed out");
    if late.is_some_and(|(call, _)| call.split(' ').count() == 2) {
        return Some("timeout".into());
    }
    // Such as the name of a temporary file. A line, a column and a version stay.
    let words = reason.split(|c: char| !c.is_ascii_alphanumeric());
    let moves = |w: &&str| w.len() > 3 && w.contains(|c: char| c.is_ascii_digit());
    let mut fixed = reason.to_owned();
    words
        .filter(moves)
        .for_each(|w| fixed = fixed.replace(w, "#"));
    Some(fixed)
}

impl Runners {
    pub fn read(failed: &Value, slot: &Value) -> Self {
        let slot = slot.as_array().into_iter().flatten().cloned();
        let (told, holds): (Vec<_>, Vec<_>) = slot.partition(marked);
        let (mut marks, mut untold) = (vec![], vec![]);
        for r in failed.as_array().into_iter().flatten() {
            let of = array![r["runner"].clone(), r["project"].clone()];
            let prior = told.iter().find(|m| m["of"] == of);
            let cause = cause(r["reason"].as_str().unwrap_or_default());
            let heard = |id: &Value, c: &str| *id == c || c == "remote" && *id == REFUSED;
            match (prior, cause) {
                (Some(m), c) if c.as_ref().is_none_or(|c| heard(&m["id"], c)) => {
                    marks.push(m.clone())
                }
                (_, Some(id)) => {
                    untold.extend(r["message"].as_js_str().cloned());
                    marks.push(object! {"id"=>id,"of"=>of,"ended"=>object!{"cause"=>CAUSE}});
                }
                _ => (),
            }
        }
        let changed = marks != told;
        Self {
            holds: holds.into(),
            marks,
            untold,
            changed,
        }
    }

    pub fn untold(&self) -> bool {
        !self.untold.is_empty()
    }

    /// Adds its line and the marks. Returns those that a silent hook stores:
    /// a runner that lists again is only forgotten.
    pub fn join(mut self, changes: &mut Changes, command: &J) -> Option<Vec<Value>> {
        let holds = changes.holds.as_ref().unwrap_or(&self.holds);
        let mut all = holds.as_array().cloned().unwrap_or_default();
        all.extend(self.marks);
        if !self.untold.is_empty() {
            let more = self.untold.len().saturating_sub(NAMED);
            self.untold.truncate(NAMED);
            let more = (more > 0).then(|| plural(more as f64, "more runner").into());
            self.untold.extend(more);
            let named = squeal_text::js::join(&self.untold, "; ");
            changes.hold_lines.push(js!["SQUEAL · ", named, ". No test of it runs until it can. Squeal tries again by itself and after each edit; `", command, " status` names the cause."]);
        } else if changes.holds.is_none() {
            return self.changed.then_some(all);
        }
        changes.holds = Some(all.into());
        None
    }
}
