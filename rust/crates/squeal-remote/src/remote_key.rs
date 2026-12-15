//! Machine identity, ordered runner-host provenance and Node pins (026 D10).
pub use crate::settings::EnvironmentMode;
use squeal_json::{Object, Value, object, quote};
use squeal_keys::{
    environment::CoreEnvironment,
    js::{is_js_whitespace, js_trim},
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MachineCore {
    pub node_version: String,
    pub platform: String,
    pub arch: String,
}

impl From<&CoreEnvironment> for MachineCore {
    fn from(c: &CoreEnvironment) -> Self {
        Self {
            node_version: c.node_version.clone(),
            platform: c.platform.clone(),
            arch: c.arch.clone(),
        }
    }
}

/// Take identity from the observed handshake, not this process. Never fold two distinct
/// UTF-16 identities into one replacement-character key in `squeal-keys`.
impl TryFrom<&squeal_wire::Host> for MachineCore {
    type Error = &'static str;

    fn try_from(host: &squeal_wire::Host) -> Result<Self, Self::Error> {
        Ok(Self {
            node_version: host
                .node_version
                .as_str()
                .ok_or("invalid host nodeVersion")?
                .into(),
            platform: host
                .platform
                .as_str()
                .ok_or("invalid host platform")?
                .into(),
            arch: host.arch.as_str().ok_or("invalid host arch")?.into(),
        })
    }
}

pub fn same_machine(a: &CoreEnvironment, b: &CoreEnvironment) -> bool {
    a.node_version == b.node_version && a.platform == b.platform && a.arch == b.arch
}

/// A local key always keeps the local install and allow-listed variables.
pub fn on_machine(core: &CoreEnvironment, m: &MachineCore) -> CoreEnvironment {
    CoreEnvironment {
        node_version: m.node_version.clone(),
        platform: m.platform.clone(),
        arch: m.arch.clone(),
        ..core.clone()
    }
}

pub fn machine_text(m: &MachineCore) -> String {
    format!("{}/{}, Node {}", m.platform, m.arch, m.node_version)
}

pub fn remote_key_status_line(target: &str, m: &MachineCore) -> String {
    format!(
        "remote {target} ({}); results keyed to remote environment",
        machine_text(m)
    )
}

// The wire client's run/environments results are ordered JSON. Keep unrecognized fields
// (including errors with lone surrogates) and the position of overwritten fields.
fn without(v: &Value, keys: &[&str]) -> Object {
    v.as_object()
        .expect("validated runner-host object")
        .iter()
        .filter(|(k, _)| !k.as_str().is_some_and(|s| keys.contains(&s)))
        .map(|(k, v)| (k, v.clone()))
        .collect()
}

pub fn attach_remote_core(environments: &[Value], core: Option<&Value>) -> Vec<Value> {
    environments
        .iter()
        .map(|e| {
            let mut out = without(e, if core.is_none() { &["core"] } else { &[] });
            if let Some(core) = core {
                out.insert("core", core.clone());
            }
            Value::Object(out)
        })
        .collect()
}

pub fn tag_report_core(report: &Value, core: &Value) -> Value {
    let mut out = without(report, &["fileCores"]);
    out.insert("executedCore", core.clone());
    out.into()
}

pub fn merged_executed_core(parts: &[Value]) -> Option<&Value> {
    let first = parts.first()?.get("executedCore")?;
    parts
        .iter()
        .all(|p| {
            p.get("fileCores").is_none()
                && p.get("executedCore").is_some_and(|core| {
                    ["nodeVersion", "platform", "arch"]
                        .iter()
                        .all(|&k| core[k] == first[k])
                })
        })
        .then_some(first)
}

pub fn merged_file_cores(parts: &[Value]) -> Option<Vec<Value>> {
    if merged_executed_core(parts).is_some() {
        return None;
    }
    let mut out = Vec::new();
    for p in parts {
        if let Some(files) = p["fileCores"].as_array() {
            out.extend_from_slice(files);
        } else if let Some(core) = p.get("executedCore") {
            for file in p["completedFiles"].as_array().into_iter().flatten() {
                out.push(object! {"testFile"=>file.clone(),"core"=>core.clone()});
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

pub fn merge_core_reports(merged: &Value, parts: &[Value]) -> Value {
    let mut out = without(merged, &["executedCore", "fileCores"]);
    if let Some(core) = merged_executed_core(parts) {
        out.insert("executedCore", core.clone());
    } else if let Some(files) = merged_file_cores(parts) {
        out.insert("fileCores", files);
    }
    out.into()
}

pub fn executed_core_of<'a>(report: &'a Value, file: &Value) -> Option<&'a Value> {
    report["fileCores"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|f| {
            f["testFile"]["project"] == file["project"] && f["testFile"]["path"] == file["path"]
        })
        .and_then(|f| f.get("core"))
        .or_else(|| report.get("executedCore"))
}

pub fn node_refusal(remote: &str, local: &str, pins: &[&str]) -> Option<String> {
    if remote == local {
        return None;
    }
    if pins.is_empty() {
        return Some(format!("Node {remote} on the remote, {local} here"));
    }
    let unmet: Vec<_> = pins
        .iter()
        .filter(|p| meets_pin(remote, p) != Some(true))
        .map(|p| quote(p))
        .collect();
    (!unmet.is_empty()).then(|| {
        format!(
            "Node {remote} on the remote does not meet the project's Node pin {} ({local} here)",
            unmet.join(", ")
        )
    })
}

type Version = [f64; 3];
fn digits(s: &str) -> Option<f64> {
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
        s.parse().ok()
    } else {
        None
    }
}

fn exact(s: &str) -> Option<Version> {
    let s = js_trim(s);
    let mut parts = s.strip_prefix('v').unwrap_or(s).split('.');
    let version = [
        digits(parts.next()?)?,
        digits(parts.next()?)?,
        digits(parts.next()?)?,
    ];
    parts.next().is_none().then_some(version)
}
const OPS: [&str; 7] = [">=", "<=", ">", "<", "=", "^", "~"];
/// None for an unrecognized pin, even in an unused alternative. Never permit on uncertainty.
pub fn meets_pin(version: &str, pin: &str) -> Option<bool> {
    let Some(have) = exact(version) else {
        return Some(false);
    };
    let mut met = false;
    for alt in pin.split("||") {
        let mut words = alt.split(is_js_whitespace).filter(|s| !s.is_empty());
        let mut all = true;
        while let Some(word) = words.next() {
            let op = OPS
                .iter()
                .copied()
                .find(|op| word.starts_with(op))
                .unwrap_or("");
            let mut range = &word[op.len()..];
            if range.is_empty() {
                range = words.next()?;
            }
            all &= meets(have, op, range)?;
        }
        met |= all;
    }
    Some(met)
}

fn meets(have: Version, op: &str, range: &str) -> Option<bool> {
    let mut text = range.strip_prefix('v').unwrap_or(range);
    if let Some((main, suffix)) = text.split_once('-') {
        if suffix.is_empty()
            || !suffix
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
        {
            return None;
        }
        text = main;
    }
    let mut bound = [0.; 3];
    let mut len = 0;
    for (i, s) in text.split('.').enumerate() {
        if i >= 3 {
            return None;
        }
        if !matches!(s, "x" | "X" | "*") {
            let n = digits(s)?;
            if i == len {
                bound[i] = n;
                len += 1;
            }
        }
    }
    if len == 0 {
        return Some(!matches!(op, "<" | ">"));
    }
    let mut next = bound;
    next[len.min(2) - 1] += 1.;
    next[2] = 0.;
    Some(match op {
        "" | "=" => have[..len] == bound[..len],
        ">=" => have >= bound,
        ">" if len == 3 => have > bound,
        ">" => have >= next,
        "<" => have < bound,
        "<=" if len == 3 => have <= bound,
        "<=" => have < next,
        "^" => have >= bound && have[0] == bound[0],
        "~" => have >= bound && have < next,
        _ => return None,
    })
}
