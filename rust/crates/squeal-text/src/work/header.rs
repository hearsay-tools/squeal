//! `noResultsText` (`src/core/delivery/header.ts`): what the unlisted line says before any
//! result, which status prints too.

use squeal_json::JsString;

use crate::js;

/// `noResultsText(command)`.
pub fn no_results_text(command: &JsString) -> JsString {
    js![
        "Squeal is still starting in this worktree and has no results yet. `",
        command,
        " status --wait 60000 <path>...` waits for the files you change."
    ]
}
