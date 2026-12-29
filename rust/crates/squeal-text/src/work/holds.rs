//! The hold texts status prints (`src/core/status/holds.ts`): each hold's `On hold:` line and
//! what a file a hold keeps queued reads. The store reads (`readHolds`) are the snapshot's.

use squeal_json::JsString;

use crate::js;
use crate::js::{js_min, num};
use crate::words::plural;
use crate::work::views::{CommandHold, Hold};
use crate::zone::{Zone, time_text};

/// `HOLD_PATHS_SHOWN`: the unmerged paths a line names before `and N more`.
pub const HOLD_PATHS_SHOWN: usize = 3;

/// `unmergedPathsText(hold)`: `helper.ts`, `a, b, c and 2 more`.
pub fn unmerged_paths_text(paths: &[JsString], path_count: f64) -> JsString {
    let shown = js::join(&paths[..paths.len().min(HOLD_PATHS_SHOWN)], ", ");
    let more = path_count - js_min(paths.len() as f64, HOLD_PATHS_SHOWN as f64);
    if more > 0.0 {
        js![shown, " and ", num(more), " more"]
    } else {
        shown
    }
}

/// `listedText(hold)`: `git lists 1 unmerged path (helper.ts)`.
fn listed_text(paths: &[JsString], path_count: f64) -> JsString {
    js![
        "git lists ",
        plural(path_count, "unmerged path"),
        " (",
        unmerged_paths_text(paths, path_count),
        ")"
    ]
}

/// `mergeEndText(hold)`.
pub fn merge_end_text(path_count: f64) -> String {
    let them = if path_count == 1.0 { "it" } else { "them" };
    format!("Resolve {them} and `git add` {them}, or abort.")
}

/// `squeal.config.json does not load: "runner" must be an object, got "nodeTest"`.
pub fn settings_text(reason: &JsString) -> JsString {
    js!["squeal.config.json does not load: ", reason]
}

pub fn settings_hint(command: &JsString) -> JsString {
    js!["`", command, " setup --check` names each problem."]
}

/// `commandText(hold)`: ``for `npm run gate` (pid 4242)``.
fn command_text(hold: &CommandHold) -> JsString {
    let pid = hold
        .pid
        .map_or(String::new(), |p| format!(" (pid {})", num(p)));
    js!["for `", hold.command, "`", pid]
}

/// `placedText(hold)`: ` locally`, ` on remote m-1`, or nothing.
fn placed_text(hold: &CommandHold) -> JsString {
    match (hold.remote, &hold.remote_machine_id) {
        (None, _) => JsString::new(),
        (Some(false), _) => " locally".into(),
        (Some(true), None) => " on a remote machine".into(),
        (Some(true), Some(id)) => js![" on remote ", id],
    }
}

/// `endingText(hold)`: why the daemon ends the hold at its next heartbeat; `None` while it holds.
fn ending_text(hold: &CommandHold, zone: &dyn Zone) -> Option<String> {
    if hold.expired {
        return Some(format!(
            "its bound passed at {}",
            time_text(hold.until, zone)
        ));
    }
    hold.gone.then(|| "its command is gone".to_owned())
}

/// `endHint(hold, command)`.
fn end_hint(hold: &CommandHold, command: &JsString) -> JsString {
    if hold.remote == Some(true) {
        js![
            "`",
            command,
            " start` keeps a live remote hold until it exits."
        ]
    } else {
        js!["`", command, " start` ends the hold."]
    }
}

/// `holdLine(hold, command)`: one hold's `On hold:` line.
pub fn hold_line(hold: &Hold, command: &JsString, zone: &dyn Zone) -> JsString {
    match hold {
        Hold::Settings {
            reason,
            partial: true,
        } => js![reason, "."],
        Hold::Settings { reason, .. } => js![
            "On hold: ",
            settings_text(reason),
            "; no test runs until it loads. ",
            settings_hint(command)
        ],
        Hold::Merge {
            since,
            paths,
            path_count,
        } => js![
            "On hold: unresolved merge since ",
            time_text(*since, zone),
            ", ",
            listed_text(paths, *path_count),
            "; no test runs until git lists none. ",
            merge_end_text(*path_count)
        ],
        Hold::Command(c) => {
            let head = js![
                "On hold: `",
                command,
                " hold` since ",
                time_text(c.since, zone),
                ", ",
                command_text(c),
                placed_text(c)
            ];
            match ending_text(c, zone) {
                Some(ending) => js![
                    head,
                    "; ",
                    ending,
                    "; the daemon ends the hold at its next heartbeat."
                ],
                None => js![
                    head,
                    ", until it exits, at most until ",
                    time_text(c.until, zone),
                    "; edits are recorded and not run. ",
                    end_hint(c, command)
                ],
            }
        }
    }
}

/// `holdLines(holds, command)`: every hold's line, after the revision line.
pub fn hold_lines(holds: Option<&[Hold]>, command: &JsString, zone: &dyn Zone) -> Vec<JsString> {
    holds
        .unwrap_or_default()
        .iter()
        .map(|h| hold_line(h, command, zone))
        .collect()
}

/// `onHoldText(hold)`: what a file a hold keeps queued reads after `queued, `.
pub fn on_hold_text(hold: &Hold) -> JsString {
    match hold {
        Hold::Merge {
            paths, path_count, ..
        } => js![
            "on hold for the unresolved merge (git lists ",
            unmerged_paths_text(paths, *path_count),
            " unmerged)"
        ],
        Hold::Command(c) => js!["on hold ", command_text(c), " until it exits"],
        Hold::Settings { .. } => "on hold until squeal.config.json loads".into(),
    }
}
