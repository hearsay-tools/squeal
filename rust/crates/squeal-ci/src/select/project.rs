use super::{
    Args, Project, add_unique,
    format::unsafe_argument,
    items,
    keep::{Prover, reads},
    load::Export,
    patterns::Patterns,
    plan::Scope,
    text,
};
use crate::versions;
use squeal_exec::{Call, Node, Policy, collect};
use squeal_json::Value;
use squeal_keys::js::{compare_utf16, sorted_unique};
use std::{collections::HashSet, path::Path, time::Duration};

const MISSING: &str = "missing-test-patterns";
pub(super) struct Target {
    pub node: Option<String>,
    platform: Option<String>,
    arch: Option<String>,
}
impl Target {
    pub fn new(args: &Args, pin: Option<&str>, cwd: &Path) -> Self {
        let os = match std::env::consts::OS {
            "macos" => "darwin",
            s => s,
        };
        let arch = match std::env::consts::ARCH {
            "x86_64" => "x64",
            "aarch64" => "arm64",
            s => s,
        };
        let target = |name: &str, value: &str| {
            args.one(name)
                .or(args.runner_env.then_some(value))
                .map(String::from)
        };
        let node = args.one("--target-node").map(String::from).or_else(|| {
            if !args.runner_env {
                return pin.map(String::from);
            }
            // No Node process owns the native command. Only probe on explicit
            // request; an unavailable runtime cannot prove an environment match.
            let argv = [std::ffi::OsStr::new("--version")];
            let mut call = Call::new("node", &argv);
            call.cwd = Some(cwd);
            let version = collect(&call, &Policy::exec_file(Duration::from_secs(5)))
                .ok()
                .and_then(|output| {
                    output
                        .output(Node::ExecFile)
                        .map(|b| String::from_utf8_lossy(b).trim().to_owned())
                });
            Some(version.unwrap_or_default())
        });
        Self {
            node,
            platform: target("--target-platform", os),
            arch: target("--target-arch", arch),
        }
    }
    fn mismatched(&self, d: &Value) -> bool {
        self.node.as_deref().is_some_and(|node| {
            let Some(actual) = d["nodeVersion"].as_str() else {
                return true;
            };
            let mut parts = actual.strip_prefix('v').unwrap_or(actual).split('.');
            node.is_empty()
                || node
                    .strip_prefix('v')
                    .unwrap_or(node)
                    .split('.')
                    .any(|p| Some(p) != parts.next())
        }) || self.platform.as_deref().is_some_and(|s| d["platform"] != s)
            || self.arch.as_deref().is_some_and(|s| d["arch"] != s)
    }
}

fn why_not<'a>(
    e: &'a Export,
    bundle: &Value,
    env: &Value,
    target: &Target,
    patterned: bool,
    files: &[&Value],
) -> Option<&'a str> {
    let Some(c) = &e.comparison else {
        return Some(
            e.summary
                .get("ignored")
                .and_then(Value::as_str)
                .unwrap_or("export-commit-unavailable"),
        );
    };
    if let Some(reason) = c.blocked.as_deref() {
        return Some(reason);
    }
    // Results saved before a raise of the adapter version are dropped once.
    let descriptor = &env["descriptor"];
    if versions::missing_listings(bundle, descriptor)
        || !versions::current(descriptor)
        || target.mismatched(descriptor)
    {
        return Some("environment-mismatch");
    }
    if !patterned && !c.added_paths.is_empty() {
        let covered: HashSet<_> = files.iter().flat_map(|f| reads(f)).collect();
        if c.added_paths.iter().any(|p| !covered.contains(p.as_str())) {
            return Some(MISSING);
        }
    }
    None
}

struct Survey<'a> {
    paths: Vec<String>,
    usable: Vec<&'a Prover<'a>>,
    reasons: Vec<String>,
    cwd: Option<String>,
}
fn survey<'a>(scope: &'a Scope<'a>, name: &str, runner: &str) -> Survey<'a> {
    let mut reasons = scope.reasons.clone();
    if let Some((_, why)) = scope.new.iter().find(|(r, _)| r == runner) {
        reasons.push(why.clone());
    }
    let forced = !reasons.is_empty();
    let mut universe = HashSet::new();
    let mut usable = Vec::new();
    let mut patterned = false;
    let mut first_patterns = None;
    for (e, prover) in scope.exports.iter().zip(&scope.provers) {
        let Some(b) = &e.bundle else {
            continue;
        };
        let Some(env) = items(&b["environments"])
            .iter()
            .find(|x| x["project"] == name)
        else {
            continue;
        };
        if first_patterns.is_none() {
            first_patterns = env.get("testPatterns");
        }
        let matcher = Patterns::new(&env["testPatterns"]);
        let files = items(&b["testFiles"])
            .iter()
            .filter(|f| f["project"] == name)
            .collect::<Vec<_>>();
        if let Some(m) = &matcher {
            universe.extend(scope.paths.iter().filter(|s| m.matches(s)));
        } else {
            let listed: HashSet<_> = files.iter().map(|f| text(&f["path"])).collect();
            universe.extend(scope.paths.iter().filter(|s| listed.contains(s.as_str())));
        }
        if let Some(why) = why_not(e, b, env, &scope.target, matcher.is_some(), &files) {
            add_unique(&mut reasons, why);
        } else if let Some(p) = prover {
            usable.push(p);
            patterned |= matcher.is_some();
        }
    }
    // A blocked export's patterns can be stale. An unpatterned list can omit
    // precisely the files that failed, so it never narrows a project alone.
    if !usable.is_empty() && !patterned {
        add_unique(&mut reasons, MISSING);
    } else if !forced && patterned {
        reasons.clear();
    }
    let cwd = first_patterns
        .and_then(|t| t["cwd"].as_str())
        .map(String::from);
    Survey {
        paths: sorted_unique(universe),
        usable,
        reasons,
        cwd,
    }
}

fn code(why: &str) -> &str {
    match why.split(':').next().unwrap_or_default() {
        s @ ("new-project"
        | "global-trigger"
        | "environment-mismatch"
        | MISSING
        | "shallow-history"
        | "export-commit-unavailable") => s,
        _ => "no-export",
    }
}

pub(super) fn plan(scope: &Scope, name: &str, runner: &str) -> Project {
    let Survey {
        paths,
        usable,
        reasons,
        cwd,
    } = survey(scope, name, runner);
    let mut p = Project {
        name: name.into(),
        runner: runner.into(),
        cwd,
        reasons,
        ..Project::default()
    };
    let mut unsafe_path = None;
    for path in paths {
        let reason = if let Some(r) = p.reasons.first() {
            code(r)
        } else {
            let mut first = None;
            if usable.iter().any(|prover| {
                let why = prover.not_kept(name, &path);
                first = first.or(why);
                why.is_none()
            }) {
                p.kept.push(path);
                continue;
            }
            first.unwrap_or("missing-from-export")
        };
        if unsafe_path.is_none() && unsafe_argument(runner, &path, p.cwd.as_deref().unwrap_or("")) {
            unsafe_path = Some(path.clone());
        }
        p.selected.push(scope.estimates.select(name, path, reason));
    }
    if p.reasons.is_empty()
        && let Some(bad) = unsafe_path
    {
        p.reasons.push(format!("unsafe-path: {bad}"));
        for path in p.kept.drain(..) {
            p.selected
                .push(scope.estimates.select(name, path, "unsafe-path"));
        }
        p.selected.sort_by(|a, b| compare_utf16(&a.path, &b.path));
    }
    p
}
