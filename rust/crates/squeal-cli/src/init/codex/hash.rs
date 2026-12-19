//! Codex's trust hash of a hook handler (`src/cli/codex/hash.ts`): a port of Codex 0.160.1's
//! `hook_hash` and `version_for_toml`, pinned against a `hooks/list` Codex recorded
//! (`docs/specifications/002-codex-adapter/research/probes/wave-0-checks/logs/q3-trust.txt`).

use sha2::{Digest, Sha256};
use squeal_json::{JsString, Object, Value};

/// Key source of hooks declared through `-c` or `thread/start` `config`.
pub(super) const LAUNCHER_KEY_SOURCE: &str = "/<session-flags>/config.toml";

/// Codex's default `additionalContextLimit`, omitted from the identity.
const DEFAULT_CONTEXT_LIMIT: f64 = 2_500.0;

/// The snake-case label Codex uses for an event in keys and identities.
pub(super) fn event_label(event: &str) -> Result<&'static str, String> {
    Ok(match event {
        "PreToolUse" => "pre_tool_use",
        "PermissionRequest" => "permission_request",
        "PostToolUse" => "post_tool_use",
        "PreCompact" => "pre_compact",
        "PostCompact" => "post_compact",
        "SessionStart" => "session_start",
        "SessionEnd" => "session_end",
        "UserPromptSubmit" => "user_prompt_submit",
        "SubagentStart" => "subagent_start",
        "SubagentStop" => "subagent_stop",
        "Stop" => "stop",
        "Interrupt" => "interrupt",
        _ => return Err(format!("unknown Codex hook event \"{event}\"")),
    })
}

/// A JavaScript number of `value`, `NaN` for anything else (as `Math.max` coerces nothing here).
fn number(value: &Value) -> f64 {
    match value {
        #[allow(clippy::cast_precision_loss)] // Safe integers, as JavaScript holds them.
        Value::Int(n) => *n as f64,
        Value::Real(x) => *x,
        _ => f64::NAN,
    }
}

/// A present, non-null property (`?? default` in TypeScript).
fn given<'a>(handler: &'a Object, key: &str) -> Option<&'a Value> {
    handler.get(key).filter(|v| !v.is_null())
}

/// `sha256:<hex>` of the handler's normalized identity, as Codex computes `currentHash`.
pub(super) fn hook_hash(
    event: &str,
    matcher: Option<&Value>,
    handler: &Object,
) -> Result<String, String> {
    let label = event_label(event)?;
    let short = event == "SessionEnd" || event == "Interrupt";
    let given_timeout = given(handler, "timeout").map_or(if short { 1.0 } else { 600.0 }, number);
    // `Math.max` and `Math.min` keep NaN, as `clamp` does and Rust's `max` does not.
    let timeout = if given_timeout.is_nan() {
        f64::NAN
    } else if short {
        given_timeout.clamp(1.0, 3.0)
    } else {
        given_timeout.max(1.0)
    };
    let mut normalized = Object::new();
    normalized.insert("type", "command");
    // `JSON.stringify` drops an undefined `command`.
    if let Some(command) = handler.get("command") {
        normalized.insert("command", command.clone());
    }
    normalized.insert("timeout", timeout);
    normalized.insert(
        "async",
        given(handler, "async")
            .cloned()
            .unwrap_or(Value::Bool(false)),
    );
    if let Some(message) = handler.get("statusMessage") {
        normalized.insert("statusMessage", message.clone());
    }
    let context = matches!(
        event,
        "PreToolUse" | "PostToolUse" | "SessionStart" | "UserPromptSubmit" | "SubagentStart"
    );
    if let Some(limit) = handler.get("additionalContextLimit").filter(|_| context)
        && number(limit) != DEFAULT_CONTEXT_LIMIT
    {
        normalized.insert("additionalContextLimit", limit.clone());
    }
    let mut identity = Object::new();
    identity.insert("event_name", label);
    identity.insert("hooks", Value::Array(vec![Value::Object(normalized)]));
    if let Some(matcher) = matcher
        && !matches!(event, "UserPromptSubmit" | "Stop" | "Interrupt")
    {
        identity.insert("matcher", matcher.clone());
    }
    let text = squeal_json::to_string(&canonical(&Value::Object(identity)));
    let digest = Sha256::digest(text.as_bytes());
    Ok(format!("sha256:{}", hex(&digest)))
}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Every command handler's trust entry `(key, hash)`, keyed
/// `<keySource>:<event>:<group>:<handler>`, in declaration order.
pub(super) fn hook_hashes(file: &Value, key_source: &str) -> Result<Vec<(String, String)>, String> {
    let events = file
        .get("hooks")
        .and_then(Value::as_object)
        .ok_or("hooks.json has no hooks object")?;
    let mut trust = Vec::new();
    for (event, groups) in events.iter() {
        let event = event.to_string_lossy();
        let groups = groups
            .as_array()
            .ok_or_else(|| format!("hooks.{event} is not a list of groups"))?;
        for (g, group) in groups.iter().enumerate() {
            let handlers = group
                .get("hooks")
                .and_then(Value::as_array)
                .ok_or_else(|| format!("hooks.{event}[{g}] has no hooks list"))?;
            for (h, handler) in handlers.iter().enumerate() {
                let handler = handler
                    .as_object()
                    .ok_or_else(|| format!("hooks.{event}[{g}].hooks[{h}] is not an object"))?;
                if handler.get("type").and_then(Value::as_str) != Some("command") {
                    continue;
                }
                let key = format!("{key_source}:{}:{g}:{h}", event_label(&event)?);
                trust.push((key, hook_hash(&event, group.get("matcher"), handler)?));
            }
        }
    }
    Ok(trust)
}

/// Object keys sorted at every level, as serde's canonical form (JavaScript's code-unit order).
fn canonical(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(canonical).collect()),
        Value::Object(object) => {
            let mut entries: Vec<(&JsString, &Value)> = object.iter().collect();
            entries.sort_by(|a, b| a.0.cmp(b.0));
            let mut sorted = Object::new();
            for (key, item) in entries {
                sorted.insert(key.clone(), canonical(item));
            }
            Value::Object(sorted)
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::{LAUNCHER_KEY_SOURCE, hook_hashes};
    use squeal_json::parse;

    const KEY: &str = "squeal-codex@squeal:hooks/hooks.json";

    /// The probe plugin's `hooks.json` of `test/cli/codex-hash.test.ts`, rebuilt.
    fn probe(post: &str) -> String {
        let l = |name: &str| format!(r#""sh \"${{PLUGIN_ROOT}}/hooks/log.sh\" {name}""#);
        format!(
            r#"{{"hooks":{{
            "SessionStart":[{{"hooks":[{{"type":"command","command":{},"timeout":2}}]}}],
            "UserPromptSubmit":[{{"hooks":[{{"type":"command","command":{},"timeout":2}}]}}],
            "PreToolUse":[{{"matcher":"*","hooks":[{{"type":"command","command":{},"timeout":2}}]}},
              {{"matcher":"apply_patch","hooks":[{{"type":"command","command":{},"timeout":2,"statusMessage":"squeal"}}]}}],
            "PostToolUse":[{{"matcher":"*","hooks":[{{"type":"command","command":{},"timeout":2,"additionalContextLimit":0}}]}}],
            "Stop":[{{"matcher":"ignored","hooks":[{{"type":"command","command":{},"timeout":2}}]}}],
            "SubagentStart":[{{"hooks":[{{"type":"command","command":{}}}]}}],
            "SessionEnd":[{{"hooks":[{{"type":"command","command":{},"timeout":3}}]}}],
            "Interrupt":[{{"hooks":[{{"type":"command","command":{},"timeout":9}}]}}]}}}}"#,
            l("SessionStart"),
            l("UserPromptSubmit"),
            l("PreToolUse"),
            l("PreToolUse-patch"),
            l(post),
            l("Stop"),
            l("SubagentStart"),
            l("SessionEnd"),
            l("Interrupt"),
        )
    }

    /// `q3-trust.txt`, "hooks/list after install", as Codex 0.160.1 listed it.
    const LISTED: [(&str, &str); 9] = [
        (
            "session_start:0:0",
            "6de2cf829e4b3f4b8519cbe32de7fbbb24ab1f6560a2c9d935ce8bcad81bb2c6",
        ),
        (
            "user_prompt_submit:0:0",
            "11f3ffa90b39747bff79f4f92139dfec49af4d84809799d1bdc64d41c6a8892b",
        ),
        (
            "pre_tool_use:0:0",
            "3a83d005564fa32bf14a63dc3ce4b39bffa7fb6d241666f40726ca0175d55140",
        ),
        (
            "pre_tool_use:1:0",
            "87d90eabdad68722196150ce1ca2b47a9f2bdbec9d6998609ff004553816b891",
        ),
        (
            "post_tool_use:0:0",
            "d92e2ebce5f27901d69f49c9bdff8c7b77b1af3235858468bc00a9637390b772",
        ),
        (
            "stop:0:0",
            "e456141f10a878ce8e35d47c86c5f87b8a5fd33513ce5a38ad72c27658727b3a",
        ),
        (
            "subagent_start:0:0",
            "22f150d3c01cbb150c806d086fc9bd8289736ee6151ab39fefb29e60206f23ce",
        ),
        (
            "session_end:0:0",
            "4d875c449ffbcffe8cb6e10b2d2cc131515fa7ff8a391aaf744b9a807e4eddc5",
        ),
        (
            "interrupt:0:0",
            "a55cb08529fb30fa202ce4244dbd0ca425cf74b255f61c0914aee426a8d915ba",
        ),
    ];

    #[test]
    fn reproduces_every_hash_codex_listed() {
        let file = parse(&probe("PostToolUse")).unwrap();
        let got = hook_hashes(&file, KEY).unwrap();
        let want: Vec<(String, String)> = LISTED
            .iter()
            .map(|(k, h)| (format!("{KEY}:{k}"), format!("sha256:{h}")))
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn reproduces_the_hash_codex_marked_modified() {
        let file = parse(&probe("PostToolUse-v2")).unwrap();
        let got = hook_hashes(&file, KEY).unwrap();
        assert_eq!(
            got[4].1,
            "sha256:02344b1bc27040fd4c71edd63fcff9aca0dcf7cfb35edffcf00caa195f8a9a8e"
        );
    }

    #[test]
    fn keys_launcher_hooks_under_session_flags_and_refuses_unknown_events() {
        let file =
            parse(r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"x"}]}]}}"#).unwrap();
        assert_eq!(
            hook_hashes(&file, LAUNCHER_KEY_SOURCE).unwrap()[0].0,
            "/<session-flags>/config.toml:stop:0:0"
        );
        let bad =
            parse(r#"{"hooks":{"Nope":[{"hooks":[{"type":"command","command":"x"}]}]}}"#).unwrap();
        assert_eq!(
            hook_hashes(&bad, KEY).unwrap_err(),
            "unknown Codex hook event \"Nope\""
        );
    }
}
