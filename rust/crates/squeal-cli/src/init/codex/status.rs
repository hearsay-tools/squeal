//! Read-only codex-runtime status, including all pinned versions (002 D7).
use super::{
    command::not_adapter,
    manifest::{check_root, node_version},
    paths::{is_adapter_root, text},
    retention::pins,
    store::{RuntimeState, read_update_state, readiness, runtime_root},
};
use squeal_json::{Value, object, to_string_pretty};
use std::path::Path;

fn state(s: &RuntimeState) -> Value {
    object! {"version"=>s.version.as_deref(),"ready"=>s.ready(),"problem"=>s.problem.as_deref()}
}
pub(super) fn run(root: &Path, data: &Path, json: bool, io: &mut crate::Io<'_>) -> u8 {
    let node = node_version();
    let r = readiness(root, data, node);
    let valid = is_adapter_root(root);
    let ready = valid && r.ready();
    let pinned = pins(data)
        .into_iter()
        .map(|version| {
            let ok = check_root(&runtime_root(data, &version), Some(&version), node).is_ok();
            object! {"version"=>version,"ready"=>ok}
        })
        .collect::<Vec<_>>();
    let status = object! {
        "schema"=>1_i64,"adapter"=>object!{"root"=>text(root),"version"=>r.adapter_version.as_deref()},
        "current"=>state(&r.current),"seed"=>state(&r.seed),"pinned"=>pinned,"ready"=>ready,
        "data"=>text(data),"adapterValid"=>valid,"selected"=>r.selected(),"update"=>read_update_state(data)
    };
    let out = if json {
        to_string_pretty(&status)
    } else {
        format_status(&status, root)
    };
    let _ = writeln!(io.stdout, "{out}");
    u8::from(!ready)
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("none")
}
fn check(u: &Value) -> String {
    if u.is_null() {
        return "Update check: none yet".to_owned();
    }
    let at = s(&u["checkedAt"]);
    let after = format!("; next scheduled check after {}", s(&u["nextCheckAt"]));
    let failure = &u["failure"];
    if failure.is_null() {
        let found = if u["outcome"] == "updated" {
            format!("selected {}", s(&u["selected"]))
        } else {
            "nothing newer".into()
        };
        return format!(
            "Update check: {found} at {at} (release {}){after}",
            s(&u["release"])
        );
    }
    let transient = if failure["transient"].as_bool() == Some(true) {
        ", transient"
    } else {
        ""
    };
    format!(
        "Update check: failed at {at}: {} ({}{transient}); last success {}{after}",
        s(&failure["message"]),
        s(&failure["code"]),
        u["lastSuccessAt"].as_str().unwrap_or("never")
    )
}
fn format_status(v: &Value, root: &Path) -> String {
    let adapter = v["adapter"]["version"].as_str().unwrap_or("unknown");
    let mut lines = vec![format!("Codex adapter {adapter} at {}", root.display())];
    if v["adapterValid"].as_bool() != Some(true) {
        lines.push(format!("  not ready: {}", not_adapter(root)));
    }
    lines.push(if v["ready"].as_bool() == Some(true) {
        format!("Codex runtime {}: ready; new Codex sessions use it", s(&v["selected"]))
    } else {
        format!("Codex runtime: not ready; new Codex sessions report validation unavailable. Run squeal codex-runtime update --plugin-root {}, or reinstall the plugin (codex plugin add squeal@hearsay)", root.display())
    });
    for name in ["current", "seed"] {
        let state = &v[name];
        let status = state["problem"]
            .as_str()
            .map_or_else(|| "ready".into(), |p| format!("not ready: {p}"));
        lines.push(format!("  {name}: {}, {status}", s(&state["version"])));
    }
    let pins = v["pinned"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let versions = |missing: bool| {
        pins.iter()
            .filter(|p| !missing || p["ready"].as_bool() == Some(false))
            .map(|p| s(&p["version"]))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let missing = versions(true);
    let mut sessions = if pins.is_empty() {
        "  sessions: none pinned".into()
    } else {
        format!("  sessions pinned to: {}", versions(false))
    };
    if !missing.is_empty() {
        sessions.push_str(&format!(
            "; missing: {missing} (those sessions report validation unavailable until restarted)"
        ));
    }
    lines.push(sessions);
    lines.push(check(&v["update"]));
    lines.join("\n")
}
