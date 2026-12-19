//! `squeal init --harness codex --print-launcher-config` (`src/cli/codex/launcher.ts` and
//! `printLauncherConfig` of `init.ts`, spec 002 D1 and D7): hooks a launcher declares in
//! `thread/start` `config`, trusted there, with `PLUGIN_ROOT` and `PLUGIN_DATA` exported.

use std::fs;
use std::path::{Path, PathBuf};

use squeal_json::{Object, Value};

use super::hash::{LAUNCHER_KEY_SOURCE, hook_hashes};
use super::paths;

/// The fixed plugin for this CLI: the one at or above the executable, or `plugins/codex` of a
/// checkout there; else the newest one in Codex's plugin cache. `None` when there is none.
fn find_plugin(io: &crate::Io<'_>) -> Option<PathBuf> {
    // `import.meta.url` of the bundle; Node resolves symlinks, whereas macOS `current_exe` does not.
    if let Some(mut dir) = std::env::current_exe()
        .ok()
        .map(|exe| fs::canonicalize(&exe).unwrap_or(exe))
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        loop {
            if paths::is_fixed_plugin(&dir) {
                return Some(dir);
            }
            let nested = dir.join("plugins").join("codex");
            if paths::is_fixed_plugin(&nested) {
                return Some(nested);
            }
            if !dir.pop() {
                break;
            }
        }
    }
    let cache = paths::cache_dir(&paths::launcher_codex_home(io));
    let newest = paths::newest(&cache, |_| true)?;
    let cached = cache.join(newest);
    paths::is_fixed_plugin(&cached).then_some(cached)
}

/// Throws when `path` cannot sit inside a command's double quotes.
fn quotable(what: &str, path: &str) -> Result<String, String> {
    if path.contains(['"', '$', '`', '\\', '\n']) {
        return Err(format!(
            "{what} path {} contains a shell metacharacter",
            squeal_json::quote(path)
        ));
    }
    Ok(format!("\"{path}\""))
}

/// The `thread/start` `config` object: `hooks.<Event>` with the plugin's groups, each command
/// preceded by the export of both paths and with `${PLUGIN_ROOT}` replaced, then `hooks.state`.
fn config(plugin_root: &str, hooks: &Value, data: &str) -> Result<Value, String> {
    let exported = format!(
        "export PLUGIN_ROOT={} PLUGIN_DATA={}; ",
        quotable("plugin", plugin_root)?,
        quotable("plugin data", data)?
    );
    let events = hooks
        .get("hooks")
        .and_then(Value::as_object)
        .ok_or("hooks.json has no hooks object")?;
    let mut expanded = Object::new();
    for (event, groups) in events.iter() {
        let groups = groups
            .as_array()
            .ok_or_else(|| format!("hooks.{event} is not a list of groups"))?;
        let mut out = Vec::with_capacity(groups.len());
        for group in groups {
            let mut group = group
                .as_object()
                .cloned()
                .ok_or_else(|| format!("hooks.{event} holds a group that is not an object"))?;
            let handlers = group
                .get("hooks")
                .and_then(Value::as_array)
                .ok_or_else(|| format!("hooks.{event} holds a group without a hooks list"))?;
            let mut mapped = Vec::with_capacity(handlers.len());
            for handler in handlers {
                let mut handler = handler.as_object().cloned().ok_or_else(|| {
                    format!("hooks.{event} holds a handler that is not an object")
                })?;
                let command = handler
                    .get("command")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("hooks.{event} holds a handler without a command"))?;
                let command = format!(
                    "{exported}{}",
                    command.replace("${PLUGIN_ROOT}", plugin_root)
                );
                handler.insert("command", command);
                mapped.push(Value::Object(handler));
            }
            group.insert("hooks", Value::Array(mapped));
            out.push(Value::Object(group));
        }
        expanded.insert(event.clone(), Value::Array(out));
    }
    let mut config = Object::new();
    for (event, groups) in expanded.iter() {
        config.insert(format!("hooks.{event}"), groups.clone());
    }
    let mut file = Object::new();
    file.insert("hooks", Value::Object(expanded));
    let mut state = Object::new();
    for (key, hash) in hook_hashes(&Value::Object(file), LAUNCHER_KEY_SOURCE)? {
        let mut trust = Object::new();
        trust.insert("trusted_hash", hash);
        state.insert(key, Value::Object(trust));
    }
    config.insert("hooks.state", Value::Object(state));
    Ok(Value::Object(config))
}

/// The plugin's `hooks/hooks.json`.
fn read_hooks(plugin_root: &Path) -> Result<Value, String> {
    let path = plugin_root.join("hooks").join("hooks.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    squeal_json::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Exit 0 with the config on stdout; 1 when the plugin is missing or its hooks unusable.
pub(super) fn print(io: &mut crate::Io<'_>) -> u8 {
    let Some(root) = find_plugin(io) else {
        let _ = writeln!(
            io.stderr,
            "squeal init: the Codex plugin (plugins/codex) is not installed beside this CLI"
        );
        return 1;
    };
    let data = paths::text(&paths::launcher_plugin_data(io));
    let built = read_hooks(&root).and_then(|hooks| config(&paths::text(&root), &hooks, &data));
    match built {
        Ok(config) => {
            let _ = writeln!(io.stdout, "{}", squeal_json::to_string_pretty(&config));
            0
        }
        Err(reason) => {
            let _ = writeln!(
                io.stderr,
                "squeal init: cannot build the launcher config: {reason}"
            );
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::config;
    use squeal_json::{Value, parse};

    const HOOKS: &str = r#"{"description":"d","hooks":{
        "SessionStart":[{"hooks":[{"type":"command","command":"node \"${PLUGIN_ROOT}/dist/a.mjs\"","timeout":2}]}],
        "PostToolUse":[{"matcher":"*","hooks":[{"type":"command","timeout":2,"command":"x ${PLUGIN_ROOT}"}]}]}}"#;

    #[test]
    fn exports_both_paths_keeps_key_order_and_trusts_each_hook() {
        let got = config("/p", &parse(HOOKS).unwrap(), "/d").unwrap();
        let keys: Vec<String> = got
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, _)| k.to_string())
            .collect();
        assert_eq!(
            keys,
            ["hooks.SessionStart", "hooks.PostToolUse", "hooks.state"]
        );
        assert_eq!(
            got["hooks.PostToolUse"][0]["hooks"][0],
            parse(r#"{"type":"command","timeout":2,"command":"export PLUGIN_ROOT=\"/p\" PLUGIN_DATA=\"/d\"; x /p"}"#).unwrap()
        );
        let state = got["hooks.state"].as_object().unwrap();
        assert_eq!(state.len(), 2);
        assert!(
            state
                .get("/<session-flags>/config.toml:post_tool_use:0:0")
                .and_then(|t| t["trusted_hash"].as_str())
                .is_some_and(|h| h.starts_with("sha256:"))
        );
    }

    #[test]
    fn refuses_a_path_with_a_shell_metacharacter() {
        let err = config("/p$x", &parse(HOOKS).unwrap(), "/d").unwrap_err();
        assert_eq!(err, r#"plugin path "/p$x" contains a shell metacharacter"#);
        assert!(config("/p", &Value::Null, "/d").is_err());
    }
}
