//! Exact environment comparison (021 D11, 026 D10). Unlike CI import, there is no pass tolerance.
use crate::remote_key::{EnvironmentMode, MachineCore, node_refusal, on_machine};
use squeal_json::{JsString, Object, Value, parse, quote, to_string};
use squeal_keys::{
    environment::{
        CoreEnvironment, EnvironmentDescriptor, EnvironmentRecord, KEY_FORMAT_VERSION,
        RunnerEnvironment, environment_record,
    },
    js::sorted_unique,
};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    ffi::OsStr,
};

pub fn allowed_variables(env: &WorktreeEnv, names: &[String]) -> Vec<(String, String)> {
    sorted_unique(names)
        .into_iter()
        .filter(|s| s != "__proto__")
        .filter_map(|name| {
            let value = env.vars().get(OsStr::new(&name))?;
            Some((name, value.to_string_lossy().into_owned()))
        })
        .collect()
}

pub struct EnvironmentSide<'a> {
    pub core: &'a CoreEnvironment,
    pub runners: &'a [RunnerEnvironment],
    pub blob: &'a dyn Fn(&str) -> Option<String>,
}

impl EnvironmentSide<'_> {
    fn record(&self, core: &CoreEnvironment, runner: &RunnerEnvironment) -> EnvironmentRecord {
        let mut runner = runner.clone();
        if let Ok(Value::Object(c)) = parse(&runner.resolved_config)
            && c.get("coverage").is_some()
        {
            let rest: Object = c
                .iter()
                .filter(|(k, _)| *k != "coverage")
                .map(|(k, v)| (k, v.clone()))
                .collect();
            runner.resolved_config = to_string(&rest.into());
        }
        environment_record(
            core,
            &runner,
            |p| Some((self.blob)(p)),
            false,
            KEY_FORMAT_VERSION,
        )
        .expect("every blob lookup is answered, including absence")
    }
}

#[derive(Default)]
pub struct DifferenceOptions<'a> {
    pub mode: Option<EnvironmentMode>,
    pub node_pins: &'a [&'a str],
}

pub fn environment_differences(
    remote: &EnvironmentSide<'_>,
    local: &EnvironmentSide<'_>,
    options: DifferenceOptions<'_>,
) -> Vec<JsString> {
    let mut texts = vec![];
    let adjusted;
    let core = if options.mode == Some(EnvironmentMode::RemoteKey) {
        if let Some(why) = node_refusal(
            &remote.core.node_version,
            &local.core.node_version,
            options.node_pins,
        ) {
            texts.push(why.into());
        }
        adjusted = on_machine(remote.core, &MachineCore::from(local.core));
        &adjusted
    } else {
        remote.core
    };
    // Map: last duplicate wins, but insertion order is that of its first appearance.
    let mut projects: BTreeMap<_, _> = remote.runners.iter().map(|r| (&r.project, r)).collect();
    for here in local.runners {
        let Some(there) = projects.remove(&here.project) else {
            texts.push(format!("project {} is not on the remote", quote(&here.project)).into());
            continue;
        };
        let a = remote.record(core, there);
        let b = local.record(local.core, here);
        if a.hash != b.hash {
            let before = texts.len();
            describe(&a.descriptor, &b.descriptor, &mut texts);
            if texts.len() == before {
                texts.push("the environment differs".into());
            }
        }
    }
    for runner in remote.runners {
        if projects.remove(&runner.project).is_some() {
            texts.push(format!("project {} is only on the remote", quote(&runner.project)).into());
        }
    }
    let mut seen = HashSet::new();
    texts.retain(|t| seen.insert(t.clone()));
    texts
}

fn listed(prefix: &str, names: &[JsString], suffix: &str) -> JsString {
    let mut text = JsString::from(prefix);
    for (i, name) in names.iter().take(5).enumerate() {
        if i > 0 {
            text.push_str(", ");
        }
        text.push_js(name);
    }
    if names.len() > 5 {
        text.push_str(&format!(" and {} more", names.len() - 5));
    }
    text.push_str(suffix);
    text
}

fn differing<K: Ord, V: Eq>(a: &[(K, V)], b: &[(K, V)]) -> Vec<JsString>
where
    for<'a> &'a K: Into<JsString>,
{
    fn map<K: Ord, V>(items: &[(K, V)]) -> BTreeMap<&K, &V> {
        items
            .iter()
            .map(|(k, v)| (k, v))
            .collect::<BTreeMap<_, _>>()
    }
    let a = map(a);
    let b = map(b);
    a.keys()
        .chain(b.keys())
        .filter(|k| a.get(**k) != b.get(**k))
        .map(|k| (*k).into())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn describe(a: &EnvironmentDescriptor, b: &EnvironmentDescriptor, texts: &mut Vec<JsString>) {
    for (part, x, y) in [
        ("runner", &a.runner_name, &b.runner_name),
        ("runner version", &a.runner_version, &b.runner_version),
        ("adapter version", &a.adapter_version, &b.adapter_version),
        ("Node", &a.node_version, &b.node_version),
        ("platform", &a.platform, &b.platform),
        ("arch", &a.arch, &b.arch),
    ] {
        if x != y {
            texts.push(format!("{part} {x} on the remote, {y} here").into());
        }
    }
    if a.installed_dependencies != b.installed_dependencies {
        texts.push(
            if a.installed_dependencies == "none" {
                "no installed dependencies on the remote"
            } else if b.installed_dependencies == "none" {
                "no installed dependencies here"
            } else {
                "installed dependencies differ"
            }
            .into(),
        );
    }
    if a.env_hash != b.env_hash {
        let set = |names: &[String]| names.iter().map(JsString::from).collect::<BTreeSet<_>>();
        let ours = set(&b.env_names);
        let theirs = set(&a.env_names);
        let apart: Vec<_> = ours.symmetric_difference(&theirs).cloned().collect();
        texts.push(if apart.is_empty() {
            listed(
                "allow-listed variables differ (values: ",
                &b.env_names.iter().map(JsString::from).collect::<Vec<_>>(),
                ")",
            )
        } else {
            listed("allow-listed variables differ (names: ", &apart, ")")
        });
    }
    let fields = differing(&a.config, &b.config);
    if !fields.is_empty() {
        texts.push(listed("config fields ", &fields, " differ"));
    }
    let files = differing(&a.files, &b.files);
    if !files.is_empty() {
        texts.push(listed("config and setup files differ: ", &files, ""));
    }
}
