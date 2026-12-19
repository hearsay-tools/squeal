//! Schema 1 in `src/cli/setup/plan.ts` field order. The test universe stays private: it
//! includes project files as well as Vitest paths and is used to preflight user globs.
use super::*;
use crate::init::codex;
use squeal_json::object;
use squeal_policy::{ConfigFile, LoadedPolicy, POLICY_FILE};
use squeal_worktree::WorktreeEnv;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Plan {
    pub json: Value,
    pub tests: Vec<String>,
}
pub(super) struct Facts<'a> {
    pub root: &'a Path,
    pub tracked: Vec<String>,
    pub manifests: BTreeMap<String, Value>,
    pub listing: listing::Listing,
    pub raw: Value,
    pub policy: Value,
}
pub(super) fn tree(root: &Path, io: &Io<'_>) -> WorktreeEnv {
    let home = (io.env)("HOME")
        .filter(|h| !h.is_empty())
        .unwrap_or_else(squeal_presence::host::home_dir);
    let mut vars = BTreeMap::new();
    if let Some(dir) = (io.env)("XDG_CONFIG_HOME") {
        vars.insert("XDG_CONFIG_HOME".into(), dir.into());
    }
    WorktreeEnv::new(
        root.into(),
        "/tmp".into(),
        io.cwd.join(home),
        "/usr/bin/git".into(),
        None,
        vars,
    )
    .expect("absolute worktree and home")
}
fn lint(f: &Facts<'_>) -> Value {
    let detected = [
        (
            "eslint",
            re!(r"^(eslint\.config\.([cm]?[jt]s)|\.eslintrc(\.(js|cjs|mjs|json|yaml|yml))?)$"),
        ),
        (
            "oxlint",
            re!(r"^(\.oxlintrc\.json|oxlint\.config\.(json|ts|mjs|js))$"),
        ),
    ]
    .into_iter()
    .map(|(tool, pattern)| {
        let installed = f
            .root
            .ancestors()
            .any(|a| a.join(format!("node_modules/{tool}/package.json")).exists());
        let files = f
            .tracked
            .iter()
            .filter(|p| {
                !re!(r"(^|/)(node_modules|fixture|fixtures|__fixtures__|docs)(/|$)").is_match(p)
                    && pattern.is_match(p.rsplit('/').next().unwrap())
            })
            .collect::<Vec<_>>();
        object! {"tool"=>tool,"installed"=>installed,"configFiles"=>files}
    })
    .collect::<Vec<_>>();
    object! {"enabled"=>yes(&f.policy["lint"]["enabled"]),"configuredTools"=>f.policy["lint"]["tools"].clone(),"detected"=>detected}
}
fn config(f: &Facts<'_>, problems: Vec<squeal_json::JsString>, r: &Value, slow: &Value) -> Value {
    let exists = f.root.join(POLICY_FILE).exists();
    let tracked = f.tracked.iter().any(|p| p == POLICY_FILE);
    let elsewhere = if exists {
        None
    } else {
        git(f.root, &["worktree", "list", "--porcelain", "-z"])
            .unwrap_or_default()
            .split('\0')
            .filter_map(|line| line.strip_prefix("worktree "))
            .map(|d| Path::new(d).join(POLICY_FILE))
            .find(|p| p.exists())
            .map(|p| p.display().to_string())
    };
    let groups = list(&slow["groups"]);
    let mut missing = vec![];
    if exists {
        let seeded = |key: &str| list(&r[key]).iter().any(|p| p["source"] == "seed");
        if seeded("nodeTest") {
            missing.push("nodeTest");
        }
        if f.raw.get("slow").is_none()
            && groups.iter().any(|g| {
                yes(&g["defaultSlow"])
                    && (g["exclude"].is_null() || !list(&g["exclude"]["kept"]).is_empty())
            })
        {
            missing.push("slow");
        }
        for k in ["pytest", "jest"] {
            if seeded(k) && f.raw.get(k).is_none() {
                missing.push(k);
            }
        }
        if f.raw["vitest"].get("exclude").is_none()
            && groups.iter().any(|g| {
                !yes(&g["declaredSlow"])
                    && list(&g["exclude"]["kept"]).is_empty()
                    && list(&g["exclude"]["into"])
                        .iter()
                        .any(|v| v["runner"] == "vitest")
            })
        {
            missing.push("vitest.exclude");
        }
    }
    object! {"path"=>POLICY_FILE,"exists"=>exists,"tracked"=>tracked,"elsewhere"=>elsewhere,"problems"=>problems,"missingKeys"=>missing}
}
fn outdated(
    config: &Value,
    instructions: &[Value],
    policy: &Value,
    tests: &[String],
    runtime: &Value,
) -> Vec<String> {
    let mut lines = strings(&config["problems"])
        .iter()
        .map(|p| format!("{POLICY_FILE}: {p}"))
        .collect::<Vec<_>>();
    if !yes(&config["exists"]) {
        lines.push(if let Some(p) = config["elsewhere"].as_str() {
            format!("{POLICY_FILE} is only in {p}: this worktree runs on defaults")
        } else {
            format!("{POLICY_FILE} is missing: worktrees run on defaults")
        });
    } else if !yes(&config["tracked"]) {
        lines.push(format!(
            "{POLICY_FILE} is not tracked by git: other worktrees run on defaults"
        ));
    }
    for key in strings(&config["missingKeys"]) {
        lines.push(format!("{POLICY_FILE} has no \"{key}\" key"));
    }
    for file in instructions {
        let path = s(&file["path"]);
        let b = &file["block"];
        match s(&b["state"]) {
            "outdated" => lines.push(format!(
                "{path}: the Squeal block is v{}, older than v1",
                squeal_json::to_string(&b["version"])
            )),
            "unterminated" => lines.push(format!(
                "{path}:{}: a Squeal block begins with no end; fix it by hand",
                squeal_json::to_string(&b["line"])
            )),
            _ => {}
        }
    }
    let mut verify = |glob: &str, where_: &str| {
        if matcher(glob).is_ok_and(|m| tests.iter().any(|p| m.matches(p))) {
            return;
        }
        let dir = config::test_glob(glob, tests);
        let hint = if glob == dir {
            String::new()
        } else {
            format!("; a directory takes /**: \"{dir}\"")
        };
        lines.push(format!(
            "{POLICY_FILE}: the {where_} \"{glob}\" selects no test file{hint}"
        ));
    };
    for g in strings(&policy["slow"]["include"]) {
        verify(g, "slow.include entry");
    }
    for (g, _) in fields(&policy["inputs"]) {
        verify(g, "inputs key");
    }
    for group in list(&policy["checks"]) {
        for g in strings(&group["tests"]) {
            verify(
                g,
                &format!("tests glob of checks group \"{}\"", s(&group["name"])),
            );
        }
    }
    if runtime["state"] == "not-ready" {
        lines.push(format!(
            "Codex runtime: not ready ({}); squeal setup prepares it, or {}",
            strings(&runtime["problems"]).join("; "),
            s(&runtime["command"])
        ));
    }
    lines
}
fn warmup(f: &Facts<'_>, r: &Value, jest: &jest::Discovery) -> (Value, Vec<String>) {
    let l = &f.listing;
    let store = l.source == "store";
    let mut known = l.paths.iter().map(String::as_str).collect::<BTreeSet<_>>();
    let mut paths = if store || yes(&r["vitest"]) {
        known.clone()
    } else {
        BTreeSet::new()
    };
    let mut runs = if matches!(l.source, "vitest" | "store") && (store || yes(&r["vitest"])) {
        l.entries.len()
    } else {
        paths.len()
    };
    let mut absent = BTreeSet::new();
    let mut targets = BTreeSet::new();
    for kind in ["nodeTest", "pytest"] {
        for p in list(&r[kind]) {
            let own = projects::files(&f.tracked, p, true);
            if !store {
                runs += own.len();
                paths.extend(own.iter().copied());
            } else if !own.is_empty()
                && !own.iter().any(|p| paths.contains(p))
                && let Some(target) = list(&f.policy[kind])
                    .iter()
                    .find(|q| q["name"] == p["name"])
                    .and_then(|q| q["container"].as_str())
            {
                absent.extend(own.iter().copied());
                targets.insert(target);
            }
            known.extend(own);
        }
    }
    known.extend(jest.paths.iter().map(String::as_str));
    if !store {
        paths.extend(jest.paths.iter().map(String::as_str));
        runs += jest
            .projects
            .iter()
            .filter_map(|p| p["testFiles"].as_i64())
            .sum::<i64>() as usize;
    }
    let mut warm = object! {"source"=>l.source,"testFiles"=>runs as i64,"paths"=>paths.len() as i64,"withoutCurrentResult"=>runs.saturating_sub(l.current) as i64};
    if !absent.is_empty() {
        insert(&mut warm, "unlistedContainerFiles", absent.len() as i64);
        insert(
            &mut warm,
            "unlistedContainers",
            targets.into_iter().collect::<Vec<_>>(),
        );
    }
    (warm, known.into_iter().map(str::to_owned).collect())
}
pub(super) fn read(
    root: &Path,
    requested: &[String],
    trust: bool,
    io: &Io<'_>,
) -> Result<Plan, String> {
    let tracked = git(root, &["ls-files", "-z"])?
        .split_terminator('\0')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let manifests = tracked
        .iter()
        .filter(|p| {
            p.rsplit('/').next() == Some("package.json")
                && !p.split('/').any(|d| d == "node_modules")
        })
        .filter_map(|p| {
            let v = read_json(&root.join(p));
            v.as_object()?;
            Some((dir(p).into(), v))
        })
        .collect();
    let file = squeal_policy::read_config(root);
    let loaded = LoadedPolicy::of(&file);
    let raw = if let ConfigFile::Object(obj) = file {
        Value::Object(obj)
    } else {
        Value::Null
    };
    let policy = Value::Object(loaded.policy);
    let listing = listing::read(root, &tracked, &policy["vitest"]);
    let f = Facts {
        root,
        tracked,
        manifests,
        raw,
        policy,
        listing,
    };
    let tree = tree(root, io);
    let jest = jest::read(&f);
    let runners = projects::runners(&f, &tree, io, &jest);
    let slow = candidates::slow(&f, &runners);
    let config = config(&f, loaded.problems, &runners, &slow);
    let harnesses = harnesses::read(root, io, requested);
    let instructions = block::files(root, &f.tracked, &harnesses);
    let named = gates::named(root, &instructions);
    let (gates, mentions) = gates::scan(root, &f.tracked, !list(&runners["nodeTest"]).is_empty());
    let runtime = codex::runtime(io);
    let mut trust = if trust && yes(&harnesses[1]["onPath"]) && !harnesses[1]["plugin"].is_null() {
        codex::read_trust(root, io)
    } else {
        object! {"state"=>"not-checked"}
    };
    insert(&mut trust, "command", "squeal init --harness codex --trust");
    let checks=list(&f.policy["checks"]).iter().map(|g|object!{"name"=>s(&g["name"]),"at"=>s(&g["at"]),"kind"=>if g.get("lint").is_some(){"lint"}else{"tests"}}).collect::<Vec<_>>();
    let (containers, path) = containers::read(&tree, &f.policy);
    let (warmup, tests) = warmup(&f, &runners, &jest);
    let outdated = outdated(&config, &instructions, &f.policy, &tests, &runtime);
    let json = object! {
        "schemaVersion"=>1_i64,"root"=>root.display().to_string(),"harnesses"=>harnesses,"runners"=>runners,"config"=>config,
        "instructions"=>instructions,"squealMentions"=>named,"gates"=>gates,"mentions"=>mentions,"slow"=>slow,
        "excluded"=>object!{"vitest"=>f.policy["vitest"]["exclude"].clone()},"codexTrust"=>trust,"codexRuntime"=>runtime,
        "warmup"=>warmup,"lint"=>lint(&f),"checks"=>checks,"containers"=>containers,"containerConsentPath"=>path,"outdated"=>outdated
    };
    Ok(Plan { json, tests })
}
