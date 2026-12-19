//! The plan's projects are either configured or proposed, never both. An explicit empty
//! list opts out. Keep the scripts a config leaves out visible with their templates.
use super::*;
use crate::init::seed;
use squeal_hosts::pytest::{
    Project,
    environment::{self, MissingEnvironment},
};
use squeal_json::{array, object};
use squeal_worktree::WorktreeEnv;
use std::collections::{BTreeMap, BTreeSet};

fn node(raw: &Value, policy: &Value, root: &Path) -> (Vec<Value>, Value) {
    let declared = raw.get("nodeTest").is_some();
    let configs = list(&policy["nodeTest"]);
    let seed = if declared && !configs.is_empty() {
        seed::Seed::default()
    } else {
        seed::read(root).unwrap_or_default()
    };
    let mut notes = vec![];
    let mut templates = vec![];
    if declared {
        for p in &seed.projects {
            let cwd = s(&p["cwd"]);
            let name = s(&p["name"]);
            let id = name.strip_prefix(&format!("{cwd}:")).unwrap_or(name);
            notes.push(format!("script \"{id}\" in {} runs node --test, and squeal.config.json declares no node:test project; add its nodeTest entry from the template below",join(cwd,"package.json")));
            templates.push(p.clone());
        }
    }
    notes.extend(
        seed.notes
            .into_iter()
            .filter(|n| !n.starts_with("seeded nodeTest project")),
    );
    templates.extend(seed.templates);
    let projects = if declared { configs } else { &seed.projects };
    let out = projects
        .iter()
        .map(|p| {
            let mut v =
                object! {"name"=>s(&p["name"]),"cwd"=>s(&p["cwd"]),"include"=>p["include"].clone()};
            for k in ["argv", "exclude"] {
                if !list(&p[k]).is_empty() {
                    insert(&mut v, k, p[k].clone());
                }
            }
            insert(&mut v, "source", if declared { "config" } else { "seed" });
            v
        })
        .collect();
    (out, object! {"notes"=>notes,"templates"=>templates})
}
fn excluded(dir: &str) -> bool {
    dir.split('/').any(|p| {
        p.starts_with('.')
            || matches!(
                p,
                "node_modules" | "fixture" | "fixtures" | "__fixtures__" | "docs"
            )
    })
}
fn pytest(
    raw: &Value,
    policy: &Value,
    tracked: &[String],
    tree: &WorktreeEnv,
    io: &Io<'_>,
) -> Vec<Value> {
    if raw["pytest"].as_array().is_some() {
        return list(&policy["pytest"]).iter().map(|p|{
        let mut v=object!{"name"=>s(&p["name"]),"cwd"=>s(&p["cwd"]),"include"=>p["include"].clone()};
        if let Some(exc)=p.get("exclude"){insert(&mut v,"exclude",exc.clone());}
        insert(&mut v,"source","config");insert(&mut v,"notes",array![]);v
    }).collect();
    }
    let mut configs = BTreeMap::new();
    for path in tracked {
        let dir = dir(path);
        if excluded(dir)
            || dir.split('/').any(|p| p == "__pypackages__")
            || !re!(r"(?:^|/)(?:\.?pytest\.(?:ini|toml)|pyproject\.toml|tox\.ini|setup\.cfg)$")
                .is_match(path)
        {
            continue;
        }
        let cwd = tree.root().join(dir);
        let config = environment::find_config(tree.root(), &cwd)
            .ok()
            .flatten()
            .filter(|c| !c.fallback && c.rootdir() == cwd);
        let tests = join(dir, "tests") + "/";
        if config.is_some()
            || path.ends_with("pyproject.toml") && tracked.iter().any(|f| f.starts_with(&tests))
        {
            configs.insert(dir, config);
        }
    }
    let mut out = vec![];
    for (&cwd, config) in &configs {
        let name = if cwd.is_empty() { "pytest" } else { cwd };
        let values = |key: &str| {
            config
                .as_ref()
                .and_then(|c| c.get(key))
                .map(|l| l.iter().map(String::as_str).collect::<Vec<_>>())
        };
        let mut bases = values("testpaths").unwrap_or_default();
        let recurse = bases.is_empty();
        if recurse {
            bases.push("");
        }
        let patterns = values("python_files").unwrap_or_else(|| vec!["test_*.py", "*_test.py"]);
        let mut include = vec![];
        for base in bases {
            for pattern in &patterns {
                include.push(join(base, &format!("**/{pattern}")));
            }
        }
        let mut exclude = vec![];
        if !include.iter().any(|g| {
            g.split('/')
                .take_while(|d| !d.contains(['*', '?', '[', '{']))
                .any(|d| d == "__pypackages__")
        }) {
            exclude.push("**/__pypackages__/**".into());
        }
        if recurse {
            for pat in values("norecursedirs").unwrap_or_else(|| {
                vec![
                    ".*",
                    "*.egg",
                    "_darcs",
                    "build",
                    "CVS",
                    "dist",
                    "node_modules",
                    "venv",
                ]
            }) {
                unique(&mut exclude, format!("**/{pat}/**"));
            }
            for &nested in configs.keys() {
                if nested != cwd
                    && let Ok(d) = Path::new(nested).strip_prefix(cwd)
                {
                    unique(&mut exclude, format!("{}/**", d.display()));
                }
            }
        }
        let mut notes = vec![];
        let mut flags = vec![];
        let env = environment::shell_split(&(io.env)("PYTEST_ADDOPTS").unwrap_or_default())
            .unwrap_or_default();
        for (src, args) in [
            ("addopts", values("addopts").unwrap_or_default()),
            ("PYTEST_ADDOPTS", env.iter().map(String::as_str).collect()),
        ] {
            for token in args {
                let flag = match token.split('=').next().unwrap() {
                    "--lf" | "--last-failed" => "--lf",
                    "--ff" | "--failed-first" => "--ff",
                    "--sw" | "--stepwise" => "--sw",
                    "--sw-skip" | "--stepwise-skip" => "--sw-skip",
                    "--looponfail" | "-f" => "--looponfail",
                    f @ ("--pdb" | "--trace" | "--snapshot-update") => f,
                    _ => continue,
                };
                unique(&mut flags, format!("{flag} (in {src})"));
            }
        }
        if !flags.is_empty() {
            notes.push(format!("pytest project \"{name}\": Squeal does not run pytest with {}, which change what runs or wait for input; remove it there, or its checks stay unknown",flags.join(", ")));
        }
        let project = Project {
            name: name.into(),
            cwd: cwd.into(),
            ..Default::default()
        };
        if let Err(e) = environment::discover(tree, &project)
            && let Some(m) = e
                .get_ref()
                .and_then(|e| e.downcast_ref::<MissingEnvironment>())
        {
            notes.push(match &m.command {
                Some(c) => format!(
                    "pytest project \"{name}\" has no environment yet; `{c}` in {} creates one",
                    if cwd.is_empty() { "the root" } else { cwd }
                ),
                None => m.note.clone(),
            });
        }
        let mut v = object! {"name"=>name,"cwd"=>cwd,"include"=>include};
        if !exclude.is_empty() {
            insert(&mut v, "exclude", exclude);
        }
        insert(&mut v, "source", "seed");
        insert(&mut v, "notes", notes);
        out.push(v);
    }
    out
}

fn jest(root: &Path, raw: &Value, policy: &Value, tracked: &[String]) -> (Vec<Value>, Vec<String>) {
    let mut notes = vec![];
    if raw["jest"].as_array().is_some() {
        return (
            list(&policy["jest"])
                .iter()
                .map(|p| {
                    let file = s(&p["config"]);
                    let mut v = object! {"name"=>s(&p["name"]),"config"=>file};
                    if let Some(project) = p.get("project") {
                        insert(&mut v, "project", project.clone());
                    }
                    insert(
                        &mut v,
                        "cwd",
                        p["cwd"].as_str().unwrap_or_else(|| dir(file)),
                    );
                    insert(&mut v, "source", "config");
                    insert(&mut v, "notes", array![]);
                    v
                })
                .collect(),
            notes,
        );
    }
    let files = tracked
        .iter()
        .filter(|p| {
            !excluded(dir(p))
                && (re!(r"(?:^|/)jest\.config\.(?:[cm]?js|ts|json)$").is_match(p)
                    || p.rsplit('/').next() == Some("package.json")
                        && read_json(&root.join(p)).get("jest").is_some())
        })
        .collect::<Vec<_>>();
    let mut taken = list(&policy["nodeTest"])
        .iter()
        .chain(list(&policy["pytest"]))
        .map(|p| s(&p["name"]).to_owned())
        .collect::<BTreeSet<_>>();
    let mut projects = vec![];
    for file in &files {
        let cwd = dir(file);
        let nested = files
            .iter()
            .filter(|p| dir(p) != cwd && Path::new(dir(p)).starts_with(cwd))
            .map(|p| p.as_str())
            .collect::<Vec<_>>();
        if !nested.is_empty() {
            notes.push(format!("skipped Jest config {file}: it lists no projects and sits above {}, whose tests it would run without their own config; Squeal seeds those instead",nested.join(", ")));
            continue;
        }
        let path = root.join(file);
        let lists = if file.ends_with("package.json") {
            read_json(&path)["jest"].get("projects").is_some()
        } else {
            fs::read_to_string(&path).is_ok_and(|t| re!(r"\bprojects\b").is_match(&t))
        };
        let installed = path
            .ancestors()
            .skip(1)
            .any(|p| p.join("node_modules/jest/package.json").exists());
        if lists {
            let why = if installed {
                "this build could not expand its projects"
            } else {
                "jest is not installed yet, and the config may list projects only Jest can expand; install jest and run squeal setup again"
            };
            notes.push(format!("skipped Jest config {file}: {why}"));
            continue;
        }
        let base = if cwd.is_empty() { "jest" } else { cwd };
        let mut name = base.to_owned();
        let mut n = 2;
        while !taken.insert(name.clone()) {
            name = format!("{base}-{n}");
            n += 1;
        }
        let reason = if installed {
            "its config was not read; its test file count is unknown"
        } else {
            "jest is not installed yet, so its config was not read; its checks stay unknown until jest 29 or 30 is installed"
        };
        let note = format!("jest project \"{name}\": {reason}");
        projects.push(object!{"name"=>name,"config"=>file.as_str(),"cwd"=>cwd,"source"=>"seed","notes"=>vec![note]});
    }
    (projects, notes)
}

pub(super) fn files<'a>(tracked: &'a [String], p: &Value, exclude: bool) -> Vec<&'a str> {
    let compile = |k: &str| {
        strings(&p[k])
            .iter()
            .filter_map(|g| matcher(&join(s(&p["cwd"]), g)).ok())
            .collect::<Vec<_>>()
    };
    let (inc, exc) = (compile("include"), compile("exclude"));
    tracked
        .iter()
        .filter(|f| {
            inc.iter().any(|m| m.matches(f)) && (!exclude || !exc.iter().any(|m| m.matches(f)))
        })
        .map(String::as_str)
        .collect()
}
fn overlaps(tracked: &[String], projects: &[Value]) -> Vec<Value> {
    let paths = projects
        .iter()
        .map(|p| files(tracked, p, true).into_iter().collect::<BTreeSet<_>>())
        .collect::<Vec<_>>();
    let mut out = vec![];
    for (i, p) in projects.iter().enumerate() {
        for (j, q) in projects.iter().enumerate().skip(i + 1) {
            let shared = paths[i].intersection(&paths[j]).count();
            if shared == 0 {
                continue;
            }
            let cwd = |n: usize| Path::new(s(&projects[n]["cwd"]));
            let (w, n) = if cwd(i) != cwd(j) && cwd(j).starts_with(cwd(i)) {
                (i, j)
            } else {
                (j, i)
            };
            let name = s(&projects[w]["name"]);
            let fix = if cwd(w) != cwd(n)
                && let Ok(rel) = cwd(n).strip_prefix(cwd(w))
                && paths[w]
                    .iter()
                    .all(|f| !Path::new(f).starts_with(cwd(n)) || paths[n].contains(f))
            {
                format!(
                    "add \"{}/**\" to the exclude of pytest project \"{name}\"",
                    rel.display()
                )
            } else {
                format!(
                    "keep each test file in one project: narrow the include of pytest project \"{name}\" or add the shared files to its exclude"
                )
            };
            out.push(object!{"projects"=>vec![s(&p["name"]),s(&q["name"])],"testFiles"=>shared as i64,"fix"=>fix});
        }
    }
    out
}
pub(super) fn runners(f: &plan::Facts<'_>, tree: &WorktreeEnv, io: &Io<'_>) -> Value {
    let detected = squeal_policy::status::vitest_detected(f.root);
    let below = f
        .manifests
        .iter()
        .filter_map(|(dir, v)| {
            (!detected
                && !dir.is_empty()
                && ["dependencies", "devDependencies"]
                    .iter()
                    .any(|&k| v[k].get("vitest").is_some()))
            .then_some(dir)
        })
        .collect::<Vec<_>>();
    let (node, left) = node(&f.raw, &f.policy, f.root);
    let py = pytest(&f.raw, &f.policy, &f.tracked, tree, io);
    let conflicts = overlaps(&f.tracked, &py);
    let (jest, notes) = jest(f.root, &f.raw, &f.policy, &f.tracked);
    object! {"vitest"=>detected,"vitestBelowRoot"=>below,"vitestProjects"=>f.listing.projects(),"nodeTest"=>node,"nodeTestLeftOut"=>left,"pytest"=>py,"pytestOverlaps"=>conflicts,"jest"=>jest,"jestNotes"=>notes}
}
