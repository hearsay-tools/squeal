//! Child-only preload settings. The hook restores the wrapped command's own
//! environment from SQUEAL_CI_GIVEN before any application code runs.
use super::*;
use squeal_keys::{files::ObjectFormat, js::sorted_unique};
use std::collections::BTreeMap;
pub(super) struct Started {
    pub root: PathBuf,
    pub temp: Temp,
    pub policy: Value,
    pub vitest: bool,
    pub vars: BTreeMap<String, String>,
}
fn preload(file: &str, require: bool) -> String {
    if require {
        return format!("--require {}", squeal_json::quote(file));
    }
    let mut url = String::from("file://");
    for b in file.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) {
            url.push(char::from(b));
        } else {
            url.push_str(&format!("%{b:02X}"));
        }
    }
    format!("--import \"{url}\"")
}
pub(super) fn start(cwd: &Path, args: &RecordArgs, plan: &Value) -> Result<Started, String> {
    let root = find_worktree_root(cwd)
        .ok_or_else(|| format!("{} is not inside a git worktree", cwd.display()))?;
    let policy: Value = squeal_policy::load_policy(&root).policy.into();
    let vitest = vitest_resolves(&root);
    let node = items(&policy["nodeTest"]);
    if !vitest && node.is_empty() {
        return Err(format!(
            "Vitest does not resolve from {} and squeal.config.json has no nodeTest entry",
            root.display()
        ));
    }
    let dist = dist();
    let temp = Temp::new().map_err(|e| format!("Squeal could not start recording ({e})"))?;
    let dir = |name: &str| temp.0.join(name).display().to_string();
    let file = |s: &str| dist.join(s).display().to_string();
    for name in ["raw", "observe", "evidence", "events", "graph"] {
        fs::create_dir(dir(name)).map_err(|e| e.to_string())?;
    }
    let inherited = env::var("NODE_OPTIONS")
        .ok()
        .and_then(|s| raw::own_node_options(&s));
    let own = inherited.as_deref().unwrap_or("").trim();
    let require = tokenize(own).is_none_or(|tokens| {
        tokens
            .iter()
            .any(|s| matches!(s.split('=').next(), Some("-r" | "--require")))
    });
    let mut settings = Object::new();
    let mut vars = BTreeMap::<String, String>::new();
    let mut hooks = vec![];
    let mut options = vec![];
    let system = env::temp_dir().canonicalize().map_err(|e| e.to_string())?;
    let mut skip = vec![];
    if !root.starts_with(&system) {
        skip.push(system.display().to_string());
    }
    skip.push(temp.0.display().to_string());
    let root_str = root.display().to_string();
    let format = match endpoints::object_format(&root)? {
        ObjectFormat::Sha1 => "sha1",
        ObjectFormat::Sha256 => "sha256",
    };
    let allowlist = &policy["env"]["allowlist"];
    if vitest {
        if !dist.join("ci/vitest-ci.cjs").is_file() {
            return Err("this Squeal has no vitest-ci.cjs (dist/ci/)".into());
        }
        hooks.push(file("ci/vitest-ci.cjs"));
        settings.insert("raw", dir("raw"));
        settings.insert("variables", allowlist.clone());
        let coverage = if !dist.join("coverage/provider.mjs").exists() {
            object! {"off"=>"no-provider","note"=>"this Squeal has no coverage/provider.mjs"}
        } else if !dist.join("cli/coverage-map.mjs").exists() {
            object! {"off"=>"no-provider","note"=>"this Squeal has no records' worker (cli/coverage-map.mjs)"}
        } else {
            object! {"provider"=>file("coverage/provider.mjs"),"worker"=>object!{"script"=>file("cli/coverage-map.mjs")},"dir"=>dir("coverage"),"root"=>&root_str,"format"=>format}
        };
        settings.insert("coverage", coverage);
        if policy["observe"]["runtimeInputs"].as_bool() != Some(false)
            && dist.join("observe/recorder.cjs").is_file()
        {
            options.push(preload(&file("observe/recorder.cjs"), require));
            vars.insert(
                "SQUEAL_OBSERVE".into(),
                to_string(&object! {"out"=>dir("observe"),"root"=>&root_str,"skip"=>skip.clone()}),
            );
        }
        if let Some(slice) = args::slice(&root, args, plan) {
            let path = dir("select.json");
            fs::write(&path, to_string(&slice)).map_err(|e| e.to_string())?;
            vars.insert("SQUEAL_CI_SELECT".into(), path);
        }
    }
    if !node.is_empty() {
        if [
            "ci/node-test-ci.cjs",
            "node-test/recorder.cjs",
            "ci/node-test-reporter.mjs",
        ]
        .iter()
        .any(|p| !dist.join(p).is_file())
        {
            return Err("this Squeal has no node-test-ci.cjs (dist/ci/)".into());
        }
        hooks.extend([file("ci/node-test-ci.cjs"), file("node-test/recorder.cjs")]);
        let variables = sorted_unique(
            node.iter()
                .flat_map(|e| entries(&e["env"]).map(|(k, _)| k))
                .chain(items(allowlist).iter().filter_map(Value::as_str)),
        );
        settings.insert("nodeTest",object!{"graph"=>dir("graph"),"events"=>dir("events"),"variables"=>variables,"skipped"=>env::var_os("NODE_TEST_CONTEXT").is_some()});
        vars.insert(
            "SQUEAL_NODE_TEST_REPORTER".into(),
            file("ci/node-test-reporter.mjs"),
        );
    }
    options.extend(hooks.iter().map(|s| preload(s, require)));
    if !own.is_empty() {
        options.push(own.to_owned());
    }
    settings.insert("hooks", hooks);
    settings.insert(
        "evidence",
        object! {"out"=>dir("evidence"),"root"=>root_str,"skip"=>skip,"format"=>format},
    );
    vars.insert("NODE_OPTIONS".into(), options.join(" "));
    vars.insert("SQUEAL_CI_RECORD".into(), to_string(&settings.into()));
    let mut given = Object::new();
    given.insert("NODE_OPTIONS", inherited);
    for k in vars.keys().chain(
        env::vars_os()
            .filter_map(|(k, _)| k.into_string().ok())
            .collect::<Vec<_>>()
            .iter(),
    ) {
        if k == "SQUEAL_OBSERVE" || k.starts_with("SQUEAL_CI_") && k != "SQUEAL_CI_GIVEN" {
            given.insert(k, Value::Null);
        }
    }
    vars.insert("SQUEAL_CI_GIVEN".into(), to_string(&given.into()));
    Ok(Started {
        root,
        temp,
        policy,
        vitest,
        vars,
    })
}
