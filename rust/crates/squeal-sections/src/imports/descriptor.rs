//! Environment descriptors and their differences (spec 018 D1, D10, D19):
//! `src/core/keys/environment-descriptor.ts` (`describeDifferences`, `importDifferences`),
//! `src/core/status/import-environment.ts` (`blockingDifferences`, `nodeGap`) and
//! `src/core/store/transfer-rekey.ts` (`rekeyedHash`). A descriptor keeps the parsed JSON's
//! values, so a part compares as JavaScript's `===` does, and its texts are JavaScript strings:
//! two parts that differ only in lone surrogates differ, and the texts naming them keep them.

use std::collections::HashSet;

use squeal_json::{JsString, Value};

use super::js::{Part, concat, strict_eq, string_of};

/// A stored descriptor `parseDescriptor` accepts.
#[derive(Debug, Clone)]
pub struct Descriptor {
    /// `keyFormat`, `project`, `runnerName`, ... `arch`, as `PLAIN` names them, each `String(v)`.
    plain: [JsString; 8],
    installed: JsString,
    env_names: Vec<JsString>,
    env_hash: JsString,
    /// `Object.entries(config)`.
    config: Vec<(JsString, Value)>,
    /// `files`' entries as a `Map` holds them: a later path replaces an earlier one's value.
    files: Vec<(JsString, Value)>,
    ci: bool,
    browser: Option<Value>,
}

/// The plain parts in `DifferencePart` order and the word that names each.
const PLAIN: [(&str, &str); 8] = [
    ("keyFormat", "key format"),
    ("project", "project"),
    ("runnerName", "runner"),
    ("runnerVersion", "runner version"),
    ("adapterVersion", "adapter version"),
    ("nodeVersion", "Node"),
    ("platform", "platform"),
    ("arch", "arch"),
];
const NODE: usize = 5;
const RUNNER: usize = 2;

/// `parseDescriptor` in `src/core/store/environments.ts`.
pub fn parse_descriptor(text: &str) -> Option<Descriptor> {
    let value = squeal_json::parse(text).ok()?;
    let d = value.as_object()?;
    let string = |key: &str| d.get(key).and_then(Value::as_js_str).cloned();
    let key_format = d
        .get("keyFormat")
        .filter(|v| matches!(v, Value::Int(_) | Value::Real(_)))?;
    let mut plain: [JsString; 8] = Default::default();
    plain[0] = string_of(key_format);
    for (i, (key, _)) in PLAIN.iter().enumerate().skip(1) {
        plain[i] = string(key)?;
    }
    let installed = string("installedDependencies")?;
    let env = d.get("env").and_then(Value::as_object)?;
    let env_names = env
        .get("names")
        .and_then(Value::as_array)?
        .iter()
        .map(string_of)
        .collect();
    let env_hash = env.get("hash").and_then(Value::as_js_str)?.clone();
    let config = entries(d.get("config")?)?;
    let files = d.get("files").and_then(Value::as_array)?;
    let ci = d.get("ci").and_then(Value::as_bool)?;
    let mut map: Vec<(JsString, Value)> = Vec::new();
    for entry in files {
        // `new Map(files)`: each entry's first and second items.
        let Some(pair) = entry.as_array() else {
            continue;
        };
        let path = pair
            .first()
            .map(string_of)
            .unwrap_or_else(|| JsString::from("undefined"));
        let hash = pair.get(1).cloned().unwrap_or(Value::Null);
        set(&mut map, path, hash);
    }
    Some(Descriptor {
        plain,
        installed,
        env_names,
        env_hash,
        config,
        files: map,
        ci,
        browser: d.get("browser").cloned(),
    })
}

/// `Object.entries(value)` of an object or array; `None` for any other value.
fn entries(value: &Value) -> Option<Vec<(JsString, Value)>> {
    match value {
        Value::Object(o) => Some(o.iter().map(|(k, v)| (k.clone(), v.clone())).collect()),
        Value::Array(items) => Some(
            items
                .iter()
                .enumerate()
                .map(|(i, v)| (JsString::from(i.to_string()), v.clone()))
                .collect(),
        ),
        _ => None,
    }
}

fn set(map: &mut Vec<(JsString, Value)>, key: JsString, value: Value) {
    match map.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = value,
        None => map.push((key, value)),
    }
}

fn get<'a>(map: &'a [(JsString, Value)], key: &JsString) -> Option<&'a Value> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

impl Descriptor {
    pub fn node_version(&self) -> &JsString {
        &self.plain[NODE]
    }

    fn runner(&self) -> &JsString {
        &self.plain[RUNNER]
    }

    fn config(&self, field: &str) -> Option<&Value> {
        get(&self.config, &JsString::from(field))
    }

    fn without(&self, tolerated: &HashSet<&str>) -> Descriptor {
        let mut d = self.clone();
        d.config
            .retain(|(name, _)| name.as_str().is_none_or(|n| !tolerated.contains(n)));
        d
    }
}

/// `describeDifferences(a, b)`'s texts: `a` the export's, `b` this worktree's.
pub fn describe_differences(a: &Descriptor, b: &Descriptor) -> Vec<JsString> {
    let mut texts = Vec::new();
    for (i, (part, word)) in PLAIN.iter().enumerate() {
        let (x, y) = (&a.plain[i], &b.plain[i]);
        if x == y {
            continue;
        }
        // `JSON.stringify(project)`: a lone surrogate written as its escape.
        let shown = |v: &JsString| {
            if *part == "project" {
                JsString::from(squeal_json::quote_js(v))
            } else {
                v.clone()
            }
        };
        let (x, y) = (shown(x), shown(y));
        texts.push(concat([
            Part::Text(word),
            Part::Text(" "),
            Part::Js(&x),
            Part::Text(" in the export, "),
            Part::Js(&y),
            Part::Text(" here"),
        ]));
    }
    if a.installed != b.installed {
        texts.push(JsString::from(if a.installed == "none" {
            "no installed dependencies in the export"
        } else if b.installed == "none" {
            "no installed dependencies here"
        } else {
            "installed dependencies differ"
        }));
    }
    if a.env_hash != b.env_hash {
        texts.push(env_difference(&a.env_names, &b.env_names));
    }
    let fields = differing_names(&a.config, &b.config);
    let files = differing_names(&a.files, &b.files);
    if !fields.is_empty() {
        let only_fields = texts.is_empty() && files.is_empty();
        let ci = if a.ci && !b.ci && only_fields {
            " (the export ran with CI set)"
        } else {
            ""
        };
        let names = listed(&fields);
        texts.push(concat([
            Part::Text("config fields "),
            Part::Js(&names),
            Part::Text(" differ"),
            Part::Text(ci),
        ]));
    }
    if !files.is_empty() {
        let names = listed(&files);
        texts.push(concat([
            Part::Text("config and setup files differ: "),
            Part::Js(&names),
        ]));
    }
    texts
}

/// `envDifference`: names set on one side only; else the values of this worktree's names.
fn env_difference(a: &[JsString], b: &[JsString]) -> JsString {
    let ours: HashSet<&JsString> = b.iter().collect();
    let theirs: HashSet<&JsString> = a.iter().collect();
    let mut seen = HashSet::new();
    let mut apart: Vec<JsString> = a
        .iter()
        .chain(b)
        .filter(|n| seen.insert(*n))
        .filter(|n| !ours.contains(n) || !theirs.contains(n))
        .cloned()
        .collect();
    // `.sort()`: UTF-16 code units, `JsString`'s order.
    apart.sort();
    let (kind, names) = if apart.is_empty() {
        ("values", listed(b))
    } else {
        ("names", listed(&apart))
    };
    concat([
        Part::Text("allow-listed variables differ ("),
        Part::Text(kind),
        Part::Text(": "),
        Part::Js(&names),
        Part::Text(")"),
    ])
}

/// `differingNames`: the sorted names whose value differs or that one side lacks.
fn differing_names(a: &[(JsString, Value)], b: &[(JsString, Value)]) -> Vec<JsString> {
    let mut seen = HashSet::new();
    let mut names: Vec<JsString> = a
        .iter()
        .chain(b)
        .map(|(name, _)| name)
        .filter(|name| seen.insert(*name))
        .filter(|name| match (get(a, name), get(b, name)) {
            (Some(x), Some(y)) => !strict_eq(x, y),
            _ => true,
        })
        .cloned()
        .collect();
    names.sort();
    names
}

/// `listed`: the first five names, then how many more.
fn listed(names: &[JsString]) -> JsString {
    const SHOWN: usize = 5;
    let mut out = JsString::new();
    for (i, name) in names.iter().take(SHOWN).enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_js(name);
    }
    if names.len() > SHOWN {
        out.push_str(&format!(" and {} more", names.len() - SHOWN));
    }
    out
}

/// `importDifferences`: `describeDifferences` with the fields D10 (Vitest) and D27 (node:test)
/// tolerate for an imported pass left out of both sides.
pub fn import_differences(exported: &Descriptor, local: &Descriptor) -> Vec<JsString> {
    if exported.runner() == "node-test" && local.runner() == "node-test" {
        return tolerating(exported, local, HashSet::from(["coverage"]));
    }
    if exported.runner() != "vitest" || local.runner() != "vitest" {
        return describe_differences(exported, local);
    }
    let mut tolerated = HashSet::from(["watch", "coverage"]);
    let is_false = |d: &Descriptor| matches!(d.browser, Some(Value::Bool(false)));
    if is_false(exported) && is_false(local) {
        tolerated.insert("browser");
    }
    // `configFieldHash(false)` and `configFieldHash(true)`.
    let rejected = Value::from(squeal_keys::digest::sha256_text("false"));
    let allowed = Value::from(squeal_keys::digest::sha256_text("true"));
    let only =
        |d: &Descriptor, want: &Value| d.config("allowOnly").is_some_and(|v| strict_eq(v, want));
    if only(exported, &rejected) && only(local, &allowed) {
        tolerated.insert("allowOnly");
    }
    tolerating(exported, local, tolerated)
}

fn tolerating(
    exported: &Descriptor,
    local: &Descriptor,
    tolerated: HashSet<&str>,
) -> Vec<JsString> {
    describe_differences(&exported.without(&tolerated), &local.without(&tolerated))
}

/// `blockingDifferences`: what keeps an imported pass of `exported` from keying as `local`.
pub fn blocking_differences(
    exported: Option<&Descriptor>,
    local: Option<&Descriptor>,
) -> Vec<JsString> {
    match (exported, local) {
        (Some(e), Some(l)) => import_differences(e, l),
        _ => vec![JsString::from("parts not recorded")],
    }
}

/// `NodeGap`: the two Nodes when they differ, and whether Node is all that differs.
pub struct NodeGap {
    pub versions: Option<(JsString, JsString)>,
    pub only_node: bool,
}

/// `nodeGap`: with this worktree's Node (and node:test's `nodeBuild`), would the export key here?
pub fn node_gap(exported: Option<&Descriptor>, local: Option<&Descriptor>) -> NodeGap {
    let (Some(exported), Some(local)) = (exported, local) else {
        return NodeGap {
            versions: None,
            only_node: false,
        };
    };
    let versions = (exported.node_version() != local.node_version()).then(|| {
        (
            exported.node_version().clone(),
            local.node_version().clone(),
        )
    });
    let mut same = exported.clone();
    same.plain[NODE] = local.node_version().clone();
    if let (Some(build), true) = (
        local.config("nodeBuild"),
        exported.config("nodeBuild").is_some(),
    ) {
        set(&mut same.config, JsString::from("nodeBuild"), build.clone());
    }
    NodeGap {
        versions,
        only_node: import_differences(&same, local).is_empty(),
    }
}

/// `rekeyedHash`: `here`'s hash when D10 finds the export's environment equal to it.
pub fn rekeyed_hash(
    exported_hash: &str,
    exported: Option<&Descriptor>,
    here: Option<(&str, Option<&Descriptor>)>,
) -> Option<String> {
    let (hash, descriptor) = here?;
    if hash == exported_hash {
        return Some(hash.to_owned());
    }
    let (Some(e), Some(h)) = (exported, descriptor) else {
        return None;
    };
    import_differences(e, h).is_empty().then(|| hash.to_owned())
}
