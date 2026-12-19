//! `squeal init --harness codex --trust` and setup's trust read (`src/cli/codex/trust.ts`, row
//! 002-17, spec 002 D1 and 005 D3 step 2): Codex trusts the plugin's hooks through its own
//! app-server, `hooks/list` then `config/batchWrite`. Squeal opens no file under `CODEX_HOME`.

use std::io::{BufRead, IsTerminal};
use std::path::Path;

use squeal_json::{Object, Value};

use super::app_server::{AppServer, AppServerError, TIMEOUT};
use super::{PLUGIN_ID, PREVIOUS_MARKETPLACE_NAME, PREVIOUS_PLUGIN_ID};

/// One hook as `hooks/list` reports it; `trust_status` is `trusted`, `untrusted` or `modified`.
struct Hook {
    key: String,
    event_name: String,
    command: String,
    current_hash: String,
    trust_status: String,
    plugin_id: String,
}

impl Hook {
    fn pending(&self) -> bool {
        self.trust_status == "untrusted" || self.trust_status == "modified"
    }

    /// `preToolUse` as hooks.json names it, `PreToolUse`.
    fn event(&self) -> String {
        let mut chars = self.event_name.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        })
    }
}

/// The commands that install the plugin (`CODEX_INSTALL_COMMANDS`).
fn install_commands() -> [String; 2] {
    [
        "codex plugin marketplace add hearsay-tools/marketplace".to_owned(),
        format!("codex plugin add {PLUGIN_ID}"),
    ]
}

/// What takes the previous id out of Codex, with no Codex session running (row 001-164).
fn previous_remove_commands() -> [String; 2] {
    [
        format!("codex plugin remove {PREVIOUS_PLUGIN_ID}"),
        format!("codex plugin marketplace remove {PREVIOUS_MARKETPLACE_NAME}"),
    ]
}

/// The hooks of the plugins `ids` names, as Codex lists them for `root`.
fn list_hooks(
    server: &mut AppServer,
    root: &Path,
    ids: &[&str],
) -> Result<Vec<Hook>, AppServerError> {
    let mut params = Object::new();
    params.insert(
        "cwds",
        Value::Array(vec![Value::from(root.to_string_lossy().into_owned())]),
    );
    let result = server.request("hooks/list", Value::Object(params))?;
    let Some(data) = result
        .as_object()
        .and_then(|r| r.get("data"))
        .and_then(Value::as_array)
    else {
        return Err(AppServerError(
            "codex app-server answered hooks/list without data".to_owned(),
        ));
    };
    let mut hooks: Vec<Hook> = Vec::new();
    for entry in data {
        let listed = entry
            .as_object()
            .and_then(|e| e.get("hooks"))
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        for hook in listed {
            let Some(plugin_id) = hook.get("pluginId").and_then(Value::as_js_str) else {
                continue;
            };
            let plugin_id = plugin_id.to_string_lossy().into_owned();
            if !ids.contains(&plugin_id.as_str()) {
                continue;
            }
            let field = |name: &str| hook.get(name).and_then(Value::as_str).map(str::to_owned);
            let (
                Some(key),
                Some(event_name),
                Some(command),
                Some(current_hash),
                Some(trust_status),
            ) = (
                field("key"),
                field("eventName"),
                field("command"),
                field("currentHash"),
                field("trustStatus"),
            )
            else {
                return Err(AppServerError(format!(
                    "codex app-server listed a hook of {plugin_id} in a shape Squeal does not know"
                )));
            };
            if !hooks.iter().any(|h| h.key == key) {
                hooks.push(Hook {
                    key,
                    event_name,
                    command,
                    current_hash,
                    trust_status,
                    plugin_id,
                });
            }
        }
    }
    Ok(hooks)
}

/// Asks on the controlling terminal; `None` when stdin or stdout is not one. End of input
/// answers the empty line, so the default no.
fn ask(question: &str, io: &mut crate::Io<'_>) -> Option<String> {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return None;
    }
    let _ = write!(io.stdout, "{question}");
    let _ = io.stdout.flush();
    let mut answer = String::new();
    let _ = std::io::stdin().lock().read_line(&mut answer);
    Some(answer)
}

/// Exit 0 when every hook of the plugin is trusted at the end, 1 otherwise, including a no.
pub(super) fn trust(root: &Path, yes: bool, io: &mut crate::Io<'_>) -> u8 {
    let mut server = match AppServer::open(root, TIMEOUT) {
        Ok(server) => server,
        Err(AppServerError(message)) => {
            let _ = writeln!(io.stderr, "squeal init: {message}");
            return 1;
        }
    };
    let code = converse(&mut server, root, yes, io).unwrap_or_else(|AppServerError(message)| {
        let _ = writeln!(io.stderr, "squeal init: {message}");
        1
    });
    server.close();
    code
}

fn converse(
    server: &mut AppServer,
    root: &Path,
    yes: bool,
    io: &mut crate::Io<'_>,
) -> Result<u8, AppServerError> {
    let listed = list_hooks(server, root, &[PLUGIN_ID, PREVIOUS_PLUGIN_ID])?;
    let (hooks, old): (Vec<Hook>, Vec<Hook>) =
        listed.into_iter().partition(|h| h.plugin_id == PLUGIN_ID);
    if !old.is_empty() {
        let trusted = old.iter().filter(|h| h.trust_status == "trusted").count();
        let mut lines = vec![format!(
            "squeal init: Codex still has the previous {PREVIOUS_PLUGIN_ID}, {trusted} of its {} hooks trusted; with no Codex session running, remove it:",
            old.len()
        )];
        lines.extend(previous_remove_commands().iter().map(|c| format!("  {c}")));
        let _ = writeln!(io.stdout, "{}", lines.join("\n"));
    }
    if hooks.is_empty() {
        let mut lines = vec![format!(
            "squeal init: Codex lists no hooks of {PLUGIN_ID}; install the plugin first:"
        )];
        lines.extend(install_commands().iter().map(|c| format!("  {c}")));
        let _ = writeln!(io.stderr, "{}", lines.join("\n"));
        return Ok(1);
    }
    let pending: Vec<&Hook> = hooks.iter().filter(|h| h.pending()).collect();
    if pending.is_empty() {
        let _ = writeln!(
            io.stdout,
            "squeal init: every hook of {PLUGIN_ID} is trusted in Codex; nothing to do"
        );
        return Ok(0);
    }
    let mut lines = vec![format!(
        "squeal init: Codex has not trusted {} hooks of {PLUGIN_ID}:",
        pending.len()
    )];
    for h in &pending {
        lines.push(format!(
            "  {:<16}  {:<9}  {}",
            h.event(),
            h.trust_status,
            h.current_hash
        ));
        lines.push(format!("    {}", h.command));
    }
    let _ = writeln!(io.stdout, "{}", lines.join("\n"));
    if !yes {
        let question = format!("Have Codex trust these {} hooks? [y/N] ", pending.len());
        let Some(answer) = ask(&question, io) else {
            let _ = writeln!(
                io.stderr,
                "squeal init: no terminal to ask on; rerun with --yes to trust them, or use /hooks in the Codex TUI; nothing changed"
            );
            return Ok(1);
        };
        let answer = answer.trim().to_ascii_lowercase();
        if answer != "y" && answer != "yes" {
            let _ = writeln!(io.stderr, "squeal init: not trusted; nothing changed");
            return Ok(1);
        }
    }
    let edits = pending
        .iter()
        .map(|h| {
            let mut edit = Object::new();
            edit.insert("keyPath", format!("hooks.state.\"{}\".trusted_hash", h.key));
            edit.insert("value", h.current_hash.as_str());
            edit.insert("mergeStrategy", "replace");
            Value::Object(edit)
        })
        .collect();
    let mut params = Object::new();
    params.insert("edits", Value::Array(edits));
    params.insert("reloadUserConfig", true);
    let written = server.request("config/batchWrite", Value::Object(params))?;
    let file_path = written
        .get("filePath")
        .and_then(Value::as_str)
        .map_or_else(String::new, |p| format!(" to {p}"));
    let after = list_hooks(server, root, &[PLUGIN_ID])?;
    let mut lines = vec![format!(
        "squeal init: Codex wrote the trust{file_path}; its hooks now:"
    )];
    for h in &after {
        lines.push(format!("  {:<16}  {}", h.event(), h.trust_status));
    }
    let _ = writeln!(io.stdout, "{}", lines.join("\n"));
    if after.iter().all(|h| h.trust_status == "trusted") {
        return Ok(0);
    }
    let _ = writeln!(
        io.stderr,
        "squeal init: Codex still lists hooks of {PLUGIN_ID} that are not trusted"
    );
    Ok(1)
}

/// Codex's trust of the plugin's hooks through `hooks/list` alone: nothing is written.
pub(super) fn read(root: &Path, _io: &crate::Io<'_>) -> Value {
    let mut fact = Object::new();
    let listed = AppServer::open(root, TIMEOUT).and_then(|mut server| {
        let hooks = list_hooks(&mut server, root, &[PLUGIN_ID]);
        server.close();
        hooks
    });
    match listed {
        Ok(hooks) if hooks.is_empty() => {
            fact.insert("state", "unavailable");
            fact.insert("reason", format!("Codex lists no hooks of {PLUGIN_ID}"));
        }
        Ok(hooks) => {
            let untrusted = hooks.iter().filter(|h| h.pending()).count();
            fact.insert(
                "state",
                if untrusted == 0 {
                    "trusted"
                } else {
                    "untrusted"
                },
            );
            fact.insert("hooks", count(hooks.len()));
            fact.insert("untrusted", count(untrusted));
        }
        Err(AppServerError(reason)) => {
            fact.insert("state", "unavailable");
            fact.insert("reason", reason);
        }
    }
    Value::Object(fact)
}

fn count(n: usize) -> Value {
    Value::from(i64::try_from(n).unwrap_or(i64::MAX))
}
