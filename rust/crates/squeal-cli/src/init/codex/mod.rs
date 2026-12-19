//! `squeal init --harness codex` and setup's Codex facts (row 032-336): the launcher config
//! (`src/cli/codex/launcher.ts`, `hash.ts`), hook trust through `codex app-server`
//! (`src/cli/codex/trust.ts`) and the fixed plugin's runtime (`src/cli/codex/runtime.ts`,
//! `src/cli/setup/codex-runtime.ts`, `src/harness/codex/adapter/**`). Codex writes its own config.
//! Only the plugin data directory holds runtime writes. See `NOTES.md` for D15 differences.

mod app_server;
mod artifact;
mod command;
mod hash;
mod launcher;
mod manifest;
mod paths;
mod publish;
mod release;
mod retention;
mod runtime;
mod status;
mod store;
mod trust;
mod update;

pub(crate) use command::command;
use std::path::Path;

use squeal_json::Value;

/// `<plugin>@<marketplace>`, as `src/cli/plugin-id.ts` names it.
pub(crate) const PLUGIN_NAME: &str = "squeal";
pub(crate) const MARKETPLACE_NAME: &str = "hearsay";
pub(crate) const PLUGIN_ID: &str = "squeal@hearsay";
const PREVIOUS_PLUGIN_ID: &str = "squeal@squeal";
const PREVIOUS_MARKETPLACE_NAME: &str = "squeal";

/// `squeal init --harness codex --print-launcher-config`: the `thread/start` `config` object as
/// JSON on stdout. Writes nothing. Exit 1 when the fixed plugin is not found beside this CLI.
pub(crate) fn launcher(io: &mut crate::Io<'_>) -> u8 {
    launcher::print(io)
}

/// `squeal init --harness codex --trust [--yes]`: lists the plugin's untrusted hooks through
/// `codex app-server`, asks (or not with `yes`) and has Codex trust exactly those. Exit 0 when
/// every hook of the plugin is trusted at the end, else 1.
pub(crate) fn trust(root: &Path, yes: bool, io: &mut crate::Io<'_>) -> u8 {
    trust::trust(root, yes, io)
}

/// Codex's trust of the plugin's hooks through `hooks/list` alone, as `squeal setup --plan`
/// reports it without its `command`: `{state: "trusted" | "untrusted", hooks, untrusted}` or
/// `{state: "unavailable", reason}`. Nothing is written.
pub(crate) fn read_trust(root: &Path, io: &crate::Io<'_>) -> Value {
    trust::read(root, io)
}

/// The fixed plugin's runtime fact (`readCodexRuntime`): `{state: "no-adapter"}` or
/// `{state: "ready" | "not-ready", adapter, runtime, problems, lastCheck, command}`.
pub(crate) fn runtime(io: &crate::Io<'_>) -> Value {
    runtime::fact(io)
}

/// The newest plain-version entry of Codex's plugin cache for `squeal@hearsay`
/// (`<CODEX_HOME>/plugins/cache/hearsay/squeal/<version>`), as `codexNewest` reads it; `None`
/// without one.
pub(crate) fn installed(io: &crate::Io<'_>) -> Option<String> {
    paths::newest(&paths::cache_dir(&paths::launcher_codex_home(io)), |_| true)
}

/// Applying setup for Codex (`prepareCodexRuntime`): selects locally or repairs once. Exit 0
/// when ready or without a fixed plugin.
pub(crate) fn prepare(runtime: &Value, io: &mut crate::Io<'_>) -> u8 {
    runtime::prepare(runtime, io)
}
