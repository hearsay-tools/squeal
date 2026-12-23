//! The remedy the no-daemon notice names (032-373, decision 18549; 011 C9). Without a stop, or
//! while a start is under way (a start wins over a stop, 0.1.357 B1), the next hook or an
//! explicit start brings the results up to date. Under an ordinary `stop`, a hook does so only
//! when it observes an edit: changes from before the stop are already in the mark's print. Under
//! `stop --until-start`, only an explicit start does. Stable 0.1.812 names the next hook in
//! every case; this is the approved D15 difference (032 spec, "Approved stop advice difference").

use squeal_json::JsString;
use squeal_presence::DaemonView;

/// What brings the results up to date, by the stop the daemon view reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Advice {
    /// No stop holds, or a start is under way.
    Hook,
    /// An ordinary stop: a hook that observes an edit, or an explicit start.
    Edit,
    /// A held stop (`--until-start`): an explicit start only.
    Start,
}

impl Advice {
    /// The stop as `stopOf` reads it for the status text: one that holds with no start current.
    pub(super) fn of(view: &DaemonView) -> Self {
        match view {
            DaemonView::Down(d) if d.stopped && d.starting.is_none() => {
                if d.until_start {
                    Self::Start
                } else {
                    Self::Edit
                }
            }
            _ => Self::Hook,
        }
    }

    /// The subject of "brings them up to date", naming `command`.
    pub(super) fn remedy(self, command: &JsString) -> JsString {
        match self {
            Self::Hook => squeal_text::js!["the next hook or `", command, " start`"],
            Self::Edit => squeal_text::js!["a hook at the next edit or `", command, " start`"],
            Self::Start => squeal_text::js!["only `", command, " start`"],
        }
    }
}
