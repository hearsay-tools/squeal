//! Read a config with its own Jest, in a bounded child. A failed read is not a
//! successful read that selected zero files, and must not drop a project.
use super::*;
use squeal_json::object;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Discovery {
    pub projects: Vec<Value>,
    pub notes: Vec<String>,
    pub paths: BTreeSet<String>,
}
const CONFIGS: [&str; 6] = [
    "jest.config.js",
    "jest.config.ts",
    "jest.config.mjs",
    "jest.config.cjs",
    "jest.config.json",
    "package.json",
];

fn probe(root: &Path, file: &str, cwd: &str, selector: &str, policy: &Value) -> Value {
    let cwd = root.join(cwd);
    let Some(manifest) = cwd
        .ancestors()
        .take_while(|d| d.starts_with(root))
        .map(|dir| dir.join("node_modules/jest/package.json"))
        .find(|p| p.is_file())
        .and_then(|p| p.canonicalize().ok())
    else {
        return Value::Null;
    };
    let pkg = read_json(&manifest);
    let major = s(&pkg["version"]).split('.').next().unwrap_or_default();
    if !matches!(major, "29" | "30")
        || (pkg["bin"].as_str().is_none() && pkg["bin"]["jest"].as_str().is_none())
    {
        return Value::Null;
    }
    let mut cmd = Command::new("node");
    let config = root.join(file);
    let env = &policy["env"];
    cmd.current_dir(cwd)
        .args(["-e", include_str!("jest.cjs")])
        .arg(manifest)
        .arg(&config)
        .arg(selector);
    if std::env::var_os("NODE_ENV").is_none() {
        cmd.env("NODE_ENV", "test");
    }
    for (k, v) in fields(env) {
        cmd.env(k, s(v));
    }
    if major == "29"
        && file.ends_with(".ts")
        && env.get("TS_NODE_PROJECT").is_none()
        && std::env::var_os("TS_NODE_PROJECT").is_none()
    {
        let nearest = config
            .ancestors()
            .skip(1)
            .take_while(|p| p.starts_with(root))
            .flat_map(|d| {
                ["tsconfig.spec.json", "tsconfig.json", "tsconfig.base.json"].map(|n| d.join(n))
            })
            .find(|p| p.is_file());
        if let Some(path) = nearest {
            cmd.env("TS_NODE_PROJECT", path);
        } else {
            cmd.env("TS_NODE_SKIP_PROJECT", "true");
        }
    }
    listing::probe(&mut cmd, 60, false)
        .and_then(|text| parse(text.trim_end().lines().next_back()?).ok())
        .unwrap_or_else(|| object! {"error"=>"reading its Jest config failed: no answer from Node"})
}

impl Discovery {
    fn add(&mut self, root: &Path, policy: &Value, name: &str, read: Value, seeded: bool) {
        let file = s(&policy["config"]);
        let cwd = policy["cwd"].as_str().unwrap_or_else(|| dir(file));
        let mut project = object! {"name"=>name,"config"=>file};
        if let Some(inline) = policy.get("project") {
            insert(&mut project, "project", inline.clone());
        }
        insert(&mut project, "cwd", cwd);
        insert(
            &mut project,
            "source",
            if seeded { "seed" } else { "config" },
        );
        let mut notes = Vec::new();
        if seeded {
            let missing = "jest is not installed yet, so its config was not read; its checks stay unknown until jest 29 or 30 is installed";
            if read.is_null() || read.get("error").is_some() {
                notes.push(format!(
                    "jest project \"{name}\": {}",
                    read["error"].as_str().unwrap_or(missing)
                ));
            }
        }
        insert(&mut project, "notes", notes);
        if let Some(paths) = read["paths"].as_array() {
            let patterns = |key: &str| {
                strings(&policy[key])
                    .into_iter()
                    .filter_map(|glob| matcher(&join(cwd, glob)).ok())
                    .collect::<Vec<_>>()
            };
            let (include, exclude) = (patterns("include"), patterns("exclude"));
            let mut count = 0;
            for abs in paths.iter().filter_map(Value::as_str) {
                let Some(path) = Path::new(abs)
                    .strip_prefix(root)
                    .ok()
                    .and_then(Path::to_str)
                else {
                    continue;
                };
                if (!include.is_empty() && !include.iter().any(|m| m.matches(path)))
                    || exclude.iter().any(|m| m.matches(path))
                {
                    continue;
                }
                self.paths.insert(path.into());
                count += 1;
            }
            insert(&mut project, "testFiles", count as i64);
        }
        self.projects.push(project);
    }
}
fn project_config(root: &Path, path: &str) -> Option<String> {
    let normalized = squeal_text::posix::normalize(path);
    let path = Path::new(&normalized);
    let rel = path.strip_prefix(root).ok()?.to_str()?;
    if path.is_file() {
        return Some(rel.into());
    }
    CONFIGS
        .iter()
        .find(|f| path.join(f).is_file())
        .map(|file| join(rel, file))
}
fn candidate(root: &Path, path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or_default();
    CONFIGS.contains(&file)
        && !projects::excluded(dir(path))
        && (file != "package.json" || read_json(&root.join(path)).get("jest").is_some())
}
fn may_list(root: &Path, file: &str) -> bool {
    let path = root.join(file);
    if file.ends_with("package.json") {
        read_json(&path)["jest"].get("projects").is_some()
    } else {
        fs::read_to_string(path).is_ok_and(|t| re!(r"\bprojects\b").is_match(&t))
    }
}
pub(super) fn read(f: &plan::Facts<'_>) -> Discovery {
    let mut out = Discovery::default();
    let root = f.root;
    if f.raw["jest"].as_array().is_some() {
        for p in list(&f.policy["jest"]) {
            let file = s(&p["config"]);
            let cwd = p["cwd"].as_str().unwrap_or_else(|| dir(file));
            out.add(
                root,
                p,
                s(&p["name"]),
                probe(root, file, cwd, s(&p["project"]), p),
                false,
            );
        }
        return out;
    }
    let files = f
        .tracked
        .iter()
        .filter(|p| candidate(root, p))
        .map(String::as_str)
        .collect::<Vec<_>>();
    let mut entries = BTreeMap::new();
    let seed = |file: &str, selector: &str| probe(root, file, dir(file), selector, &Value::Null);
    for &file in &files {
        let read = seed(file, "");
        let listed = list(&read["projects"]);
        if !listed.is_empty() {
            let n = listed.len();
            out.notes.push(format!(
                "Jest config {file} lists {n} project{}: Squeal seeds each, not the config itself",
                if n == 1 { "" } else { "s" }
            ));
            for p in listed.iter().filter_map(Value::as_str) {
                if let Some(config) = project_config(root, p) {
                    entries
                        .entry((config.clone(), String::new()))
                        .or_insert_with(|| seed(&config, ""));
                } else {
                    out.notes.push(format!("Jest config {file} lists {p}, which holds no Jest config inside the worktree"));
                }
            }
            for selector in strings(&read["inline"]) {
                entries.insert((file.to_owned(), selector.to_owned()), seed(file, selector));
            }
            continue;
        }
        let cwd = dir(file);
        let nested = files
            .iter()
            .copied()
            .filter(|p| dir(p) != cwd && Path::new(dir(p)).starts_with(cwd))
            .collect::<Vec<_>>();
        if !nested.is_empty() {
            out.notes.push(format!("skipped Jest config {file}: it lists no projects and sits above {}, whose tests it would run without their own config; Squeal seeds those instead",nested.join(", ")));
        } else if cwd.is_empty() && read["paths"].as_array().is_some_and(Vec::is_empty) {
            out.notes.push(format!(
                "skipped Jest config {file}: it lists no projects and selects no test file"
            ));
        } else if read.is_null() && may_list(root, file) {
            out.notes.push(format!("skipped Jest config {file}: jest is not installed yet, and the config may list projects only Jest can expand; install jest and run squeal setup again"));
        } else {
            entries.entry((file.into(), String::new())).or_insert(read);
        }
    }
    let mut taken = list(&f.policy["nodeTest"])
        .iter()
        .chain(list(&f.policy["pytest"]))
        .map(|p| s(&p["name"]).to_owned())
        .collect::<BTreeSet<_>>();
    for ((file, selector), read) in entries {
        let base = if dir(&file).is_empty() {
            "jest"
        } else {
            dir(&file)
        };
        let mut name = s(&read["name"]).to_owned();
        if name.is_empty() || taken.contains(&name) {
            name = base.to_owned();
        }
        let mut n = 2;
        while !taken.insert(name.clone()) {
            name = format!("{base}-{n}");
            n += 1;
        }
        let mut policy = object! {"config"=>file};
        if !selector.is_empty() {
            insert(&mut policy, "project", selector);
        }
        out.add(root, &policy, &name, read, true);
    }
    out
}
