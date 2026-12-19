//! Setup's Codex runtime fact and its preparation (`src/cli/setup/codex-runtime.ts`, row
//! 002-34, spec 002 D7): a plugin installed and trusted is not ready by itself; a new session
//! must find a complete runtime, the current one or the seed.

use std::path::{Path, PathBuf};

use squeal_json::{Object, Value};

use super::manifest::node_version;
use super::paths::{self, is_adapter_root, text};
use super::store::{self, read_update_state, readiness, select_new};

/// The installed fixed plugin: `SQUEAL_ADAPTER_ROOT` when it is one, else the newest adapter
/// in Codex's plugin cache (`codexAdapterRoot`).
fn adapter_root(io: &crate::Io<'_>) -> Option<PathBuf> {
    if let Some(named) = paths::set(io, "SQUEAL_ADAPTER_ROOT")
        && is_adapter_root(Path::new(&named))
    {
        return Some(PathBuf::from(named));
    }
    let cache = paths::cache_dir(&paths::runtime_codex_home(io));
    let newest = paths::newest(&cache, is_adapter_root)?;
    Some(cache.join(newest))
}

fn optional(value: Option<String>) -> Value {
    value.map_or(Value::Null, Value::from)
}

/// `readCodexRuntime`: `{state: "no-adapter"}`, or the adapter's readiness for a new session.
pub(super) fn fact(io: &crate::Io<'_>) -> Value {
    let mut fact = Object::new();
    let Some(root) = adapter_root(io) else {
        fact.insert("state", "no-adapter");
        return Value::Object(fact);
    };
    let data = paths::runtime_data(io);
    let r = readiness(&root, &data, node_version());
    let ready = is_adapter_root(&root) && r.ready();
    fact.insert("state", if ready { "ready" } else { "not-ready" });
    let mut adapter = Object::new();
    adapter.insert("root", text(&root));
    adapter.insert("version", optional(r.adapter_version.clone()));
    fact.insert("adapter", Value::Object(adapter));
    fact.insert("runtime", optional(r.selected()));
    let problems = if ready {
        Vec::new()
    } else {
        let problem = |p: &Option<String>| p.clone().unwrap_or_else(|| "ready".to_owned());
        vec![
            Value::from(format!("current runtime: {}", problem(&r.current.problem))),
            Value::from(format!("seed: {}", problem(&r.seed.problem))),
        ]
    };
    fact.insert("problems", Value::Array(problems));
    let last_check = read_update_state(&data).map_or(Value::Null, |u| {
        let mut check = Object::new();
        check.insert("outcome", u["outcome"].clone());
        // `failure?.code ?? null`.
        let code = u
            .get("failure")
            .filter(|f| f.as_object().is_some())
            .and_then(|f| f.get("code"))
            .cloned()
            .unwrap_or(Value::Null);
        check.insert("failure", code);
        Value::Object(check)
    });
    fact.insert("lastCheck", last_check);
    fact.insert(
        "command",
        format!(
            "squeal codex-runtime {} --plugin-root {}",
            if ready { "ensure" } else { "update" },
            text(&root)
        ),
    );
    Value::Object(fact)
}

fn ready(selected: store::Selected, io: &mut crate::Io<'_>) -> u8 {
    let _ = writeln!(
        io.stdout,
        "Codex runtime {} ready ({}) in {}",
        selected.version,
        selected.source,
        text(&selected.root)
    );
    0
}

pub(super) fn ensure(root: &Path, data: &Path, io: &mut crate::Io<'_>) -> u8 {
    match select_new(root, data, node_version()) {
        Ok(selected) => ready(selected, io),
        Err(error) => {
            let _ = writeln!(io.stderr, "squeal codex-runtime ensure: {}", error.message);
            1
        }
    }
}

/// Local selection first. Only setup repairs a failed ensure, and only once.
pub(super) fn prepare(runtime: &Value, io: &mut crate::Io<'_>) -> u8 {
    let Some(root) = runtime["adapter"]["root"].as_str().map(Path::new) else {
        return 0;
    };
    let data = paths::runtime_data(io);
    match select_new(root, &data, node_version()) {
        Ok(selected) => return ready(selected, io),
        Err(error) => {
            let _ = writeln!(
                io.stdout,
                "squeal setup: no complete Codex runtime here ({}); downloading the latest release",
                error.message
            );
        }
    }
    if let Err(e) = super::update::run(root, &data, None, false, io) {
        let _ = writeln!(io.stderr, "squeal setup: {e}");
        return 1;
    }
    ensure(root, &data, io)
}
