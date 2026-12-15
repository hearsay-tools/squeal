//! Plan-level scope, D37. A blocked export can name a project, but cannot
//! vouch for a pattern or keep a file. One usable export suffices per file.
use super::{
    Args, Plan, Project, add_unique, config,
    git::Input,
    items,
    keep::Prover,
    load::Export,
    patterns::Glob,
    project::{self, Target},
    say,
    shards::{self, Estimates},
    strings, text,
};
use squeal_json::Value;
use squeal_keys::js::sorted_unique;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

pub(super) fn runner(env: &Value) -> &str {
    env["descriptor"]["runnerName"]
        .as_str()
        .unwrap_or("unknown")
}

fn discovered(globs: &[Option<Glob>], path: &str, known: Option<&HashSet<&str>>) -> bool {
    let candidates = std::iter::once(path).chain(path.match_indices('/').map(|(i, _)| &path[..i]));
    for at in candidates {
        let dir = if at == path {
            path.rsplit_once('/').map_or("", |(d, _)| d)
        } else {
            at
        };
        if known.is_some_and(|s| s.contains(dir)) {
            continue;
        }
        if globs
            .iter()
            .any(|g| g.as_ref().map_or(at == path, |m| m.matches(at)))
        {
            return true;
        }
    }
    false
}

fn new_projects(exports: &[Export]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for e in exports {
        let (Some(b), Some(c)) = (&e.bundle, &e.comparison) else {
            continue;
        };
        let mut cwds: HashMap<&str, HashSet<&str>> = HashMap::new();
        for env in items(&b["environments"]) {
            let cwd = env
                .get("testPatterns")
                .map_or("\0unknown", |t| text(&t["cwd"]));
            cwds.entry(runner(env)).or_default().insert(cwd);
        }
        let mut discovery = b["projectDiscovery"]
            .as_object()
            .into_iter()
            .flat_map(|o| o.iter())
            .filter_map(|(k, v)| Some((k.as_str()?, v)))
            .collect::<Vec<_>>();
        if cwds.contains_key("vitest") && b["projectDiscovery"].get("vitest").is_none() {
            discovery.push(("vitest", &Value::Null));
        }
        for (r, patterns) in discovery {
            if found.iter().any(|(name, _)| name == r) {
                continue;
            }
            let globs = strings(patterns)
                .map(|g| {
                    Glob::new(
                        g.strip_prefix("./").unwrap_or(g).trim_end_matches('/'),
                        true,
                    )
                })
                .collect::<Vec<_>>();
            if let Some(hit) = c.added_paths.iter().find(|p| {
                let base = p.rsplit('/').next().unwrap_or("");
                (r == "vitest"
                    && (base.starts_with("vitest.config.")
                        || base.starts_with("vitest.workspace.")))
                    || discovered(&globs, p, cwds.get(r))
            }) {
                found.push((r.to_owned(), format!("new-project: {hit}")));
            }
        }
    }
    found
}

pub(super) struct Scope<'a> {
    pub reasons: Vec<String>,
    pub new: Vec<(String, String)>,
    pub paths: &'a [String],
    pub exports: &'a [Export],
    pub provers: Vec<Option<Prover<'a>>>,
    pub estimates: Estimates<'a>,
    pub target: Target,
}
fn projects(input: &Input, args: &Args, target: Target) -> (Vec<Project>, Vec<String>) {
    let mut reasons = input.fallback.clone();
    let mut paths: &[String] = &[];
    let mut rules = &[][..];
    if let Some(t) = &input.tree {
        paths = &t.paths;
        if let Some(r) = &t.config.rules {
            rules = r;
        } else {
            reasons.push(config::TRIGGER.into());
        }
    }
    let new = if reasons.is_empty() {
        new_projects(&input.exports)
    } else {
        vec![]
    };
    let bundles = input
        .exports
        .iter()
        .filter_map(|e| e.bundle.as_ref())
        .collect::<Vec<_>>();
    let mut known = HashMap::new();
    for b in &bundles {
        for env in items(&b["environments"]) {
            known
                .entry(text(&env["project"]))
                .or_insert_with(|| runner(env));
        }
    }
    let filter = args.one("--runner");
    let named = sorted_unique(args.all("--project"));
    if (known.is_empty() && reasons.is_empty())
        || filter.is_some_and(|r| !known.values().any(|&v| v == r))
    {
        add_unique(&mut reasons, "no-export");
    }
    for (r, why) in &new {
        if named.is_empty() && filter.is_none_or(|f| f == r) && !known.values().any(|v| v == r) {
            reasons.push(why.clone());
        }
    }
    let provers = input
        .exports
        .iter()
        .map(|e| {
            let c = e.comparison.as_ref()?;
            if c.blocked.is_some() {
                return None;
            }
            Some(Prover::new(e.bundle.as_ref()?, c, rules))
        })
        .collect();
    let scope = Scope {
        reasons,
        new,
        paths,
        exports: &input.exports,
        provers,
        estimates: Estimates::new(bundles),
        target,
    };
    let mut projects = Vec::new();
    for p in sorted_unique(known.keys()) {
        let runner = known[p.as_str()];
        if filter.is_some_and(|f| f != runner) || (!named.is_empty() && !named.contains(&p)) {
            continue;
        }
        projects.push(project::plan(&scope, &p, runner));
    }
    for p in named {
        if !known.contains_key(p.as_str()) {
            projects.push(Project {
                name: p,
                runner: filter.unwrap_or("unknown").into(),
                reasons: vec!["no-export".into()],
                ..Project::default()
            });
        }
    }
    (projects, scope.reasons)
}

pub(super) fn make(input: Input, args: &Args, cwd: &Path, err: &mut String) -> Plan {
    let pin = input.pin.as_deref().filter(|s| {
        let v = s.strip_prefix('v').unwrap_or(s);
        v.split('.').count() <= 3 && v.split('.').all(super::args::digits)
    });
    if pin.is_none()
        && let Some(raw) = &input.pin
    {
        say(
            err,
            &format!("Node pin \"{raw}\" names no version to check"),
        );
    }
    let target = Target::new(args, pin, cwd);
    let unchecked = target.node.is_none();
    let (projects, mut reasons) = projects(&input, args, target);
    for p in &projects {
        for r in &p.reasons {
            add_unique(&mut reasons, r);
        }
    }
    let bins = shards::pack(&projects, args.shards, !reasons.is_empty());
    let exports = input
        .exports
        .into_iter()
        .map(|mut e| {
            if unchecked && e.comparison.is_some() {
                e.summary.insert("envUnchecked", true);
            }
            e.summary.into()
        })
        .collect();
    reasons.retain({
        let mut seen = HashSet::new();
        move |r| seen.insert(r.clone())
    });
    Plan {
        commit: input.tree.map(|t| t.commit),
        exports,
        reasons,
        projects,
        bins,
    }
}
