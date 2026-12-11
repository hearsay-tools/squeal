//! What the policy needs once the whole file is merged (`settle` in `src/core/daemon/policy.ts`):
//! Jest names unique across runners (spec 028 D1), each project's container declared (027 D4),
//! the check groups' projects, lint tools and `after` (`policy-checks-settle.ts`, 019 D1), and
//! the daemon's exit bounds (`withExits`, 026 D2.2).

use std::collections::{HashMap, HashSet};

use squeal_json::{JsString, Object, Value};

use crate::checks::{group_after, group_name, is_lint, moment_index};
use crate::text::{is, js, quote};

/// `settleJestNames`: a Jest project with the name of a `nodeTest` or `pytest` project is skipped.
pub(crate) fn jest_names(policy: &mut Object, problems: &mut Vec<JsString>) {
    let taken: HashSet<JsString> = ["nodeTest", "pytest"]
        .iter()
        .flat_map(|list| projects(policy, list))
        .filter_map(|project| name(project).cloned())
        .collect();
    let jest = projects(policy, "jest");
    if jest.is_empty() {
        return;
    }
    let kept: Vec<Value> = jest
        .iter()
        .filter(|project| {
            let Some(name) = name(project).filter(|name| taken.contains(*name)) else {
                return true;
            };
            problems.push(js!(
                "\"jest\" project ",
                quote(name),
                " has the name of another project, and names are unique across runners; it is skipped"
            ));
            false
        })
        .cloned()
        .collect();
    if kept.len() != jest.len() {
        policy.insert("jest", kept);
    }
}

/// `settleContainers`: a project naming a container `containers` does not declare is skipped.
pub(crate) fn containers(policy: &mut Object, problems: &mut Vec<JsString>) {
    let declared: Vec<JsString> = policy
        .get("containers")
        .and_then(Value::as_object)
        .map(|c| c.iter().map(|(name, _)| name.clone()).collect())
        .unwrap_or_default();
    for list in ["nodeTest", "pytest", "jest"] {
        let projects = projects(policy, list);
        let kept: Vec<Value> = projects
            .iter()
            .filter(|project| {
                let Some(container) = project.get("container").and_then(Value::as_js_str) else {
                    return true;
                };
                if declared.contains(container) {
                    return true;
                }
                let name = name(project).map(quote).unwrap_or_default();
                problems.push(js!(
                    "\"",
                    list,
                    "\" project ",
                    name,
                    " names container ",
                    quote(container),
                    ", which \"containers\" does not declare; it is skipped"
                ));
                false
            })
            .cloned()
            .collect();
        if kept.len() != projects.len() {
            policy.insert(list, kept);
        }
    }
}

fn projects<'a>(policy: &'a Object, list: &str) -> &'a [Value] {
    policy
        .get(list)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn name(project: &Value) -> Option<&JsString> {
    project.get("name").and_then(Value::as_js_str)
}

/// `settleChecks`: the groups kept, in order, and one problem per group left out.
pub(crate) fn checks(policy: &mut Object, problems: &mut Vec<JsString>) {
    let groups: Vec<Value> = projects(policy, "checks").to_vec();
    let mut why: Vec<Option<JsString>> = groups.iter().map(|g| key_problem(policy, g)).collect();
    let defaults = default_moments(policy);
    loop {
        let alive: Vec<usize> = (0..groups.len()).filter(|&i| why[i].is_none()).collect();
        let by_name: HashMap<&JsString, usize> =
            alive.iter().map(|&i| (group_name(&groups[i]), i)).collect();
        let found: Vec<(usize, JsString)> = alive
            .iter()
            .filter_map(|&i| {
                after_problem(i, &groups, &by_name, &defaults)
                    .or_else(|| cycle_of(i, &groups, &by_name))
                    .map(|problem| (i, problem))
            })
            .collect();
        if found.is_empty() {
            break;
        }
        for (i, problem) in found {
            why[i] = Some(problem);
        }
    }
    if why.iter().all(Option::is_none) {
        return;
    }
    let mut kept = Vec::new();
    for (group, why) in groups.iter().zip(why) {
        match why {
            None => kept.push(group.clone()),
            Some(problem) => problems.push(js!(
                "\"checks\" group \"",
                group_name(group),
                "\": ",
                problem,
                "; it is left out"
            )),
        }
    }
    policy.insert("checks", kept);
}

/// `defaultGroups(policy)`'s names and moments: `tests` at `edit`, `slow` by `slow.trigger`.
fn default_moments(policy: &Object) -> [(&'static str, &'static str); 2] {
    let continuous =
        policy.get("slow").and_then(|s| s.get("trigger")) == Some(&Value::from("continuous"));
    let require =
        policy.get("stop").and_then(|s| s.get("requireSlowSuite")) == Some(&Value::Bool(true));
    let slow_at = if continuous {
        "edit"
    } else if require {
        "stop"
    } else {
        "pause"
    };
    [("tests", "edit"), ("slow", slow_at)]
}

fn key_problem(policy: &Object, group: &Value) -> Option<JsString> {
    if is_lint(group) {
        let tools = group.get("lint")?.as_array()?;
        let run: Vec<&Value> = policy
            .get("lint")
            .and_then(|lint| lint.get("tools"))
            .and_then(Value::as_array)
            .map(|tools| tools.iter().collect())
            .unwrap_or_default();
        let missing = tools.iter().find(|tool| !run.contains(tool))?;
        let missing = missing.as_js_str()?;
        return Some(js!(
            "\"lint\" names \"",
            missing,
            "\", which \"lint.tools\" does not run"
        ));
    }
    let project = group.get("project")?.as_js_str()?;
    let runner = group.get("runner")?.as_js_str()?;
    let list = ["nodeTest", "pytest"]
        .into_iter()
        .find(|list| is(runner, list))?;
    if projects(policy, list)
        .iter()
        .any(|p| name(p) == Some(project))
    {
        return None;
    }
    Some(js!(
        "\"project\" names no ",
        runner,
        " project \"",
        project,
        "\""
    ))
}

fn after_problem(
    i: usize,
    groups: &[Value],
    by_name: &HashMap<&JsString, usize>,
    defaults: &[(&str, &str); 2],
) -> Option<JsString> {
    let group = &groups[i];
    let own = group.get("at")?.as_js_str()?;
    for after in group_after(group) {
        let named = by_name.get(after).map(|&n| &groups[n]);
        if named.is_some_and(is_lint) {
            return Some(js!(
                "\"after\" names \"",
                after,
                "\", a lint group; a group follows test groups only"
            ));
        }
        let at = match named {
            Some(named) => named.get("at").and_then(Value::as_js_str).cloned(),
            None => defaults
                .iter()
                .find(|(name, _)| is(after, name))
                .map(|(_, at)| JsString::from(*at)),
        };
        let Some(at) = at else {
            let left_out = groups.iter().any(|other| group_name(other) == after);
            return Some(if left_out {
                js!("\"after\" names \"", after, "\", a group that is left out")
            } else {
                js!("\"after\" names no group \"", after, "\"")
            });
        };
        if moment_index(&at) > moment_index(own) {
            return Some(js!(
                "\"after\" names \"",
                after,
                "\", a group at \"",
                at,
                "\", later than its own \"",
                own,
                "\""
            ));
        }
    }
    None
}

/// `cycleOf`: a cycle through the group by `after` among the alive groups, as text.
fn cycle_of(i: usize, groups: &[Value], by_name: &HashMap<&JsString, usize>) -> Option<JsString> {
    let own = group_name(&groups[i]);
    let mut seen: HashSet<&JsString> = HashSet::new();
    let mut paths: Vec<Vec<&JsString>> = vec![vec![own]];
    while let Some(path) = paths.pop() {
        let last = *path.last()?;
        let Some(&n) = by_name.get(last) else {
            continue;
        };
        for next in group_after(&groups[n]) {
            if next == own {
                let mut text = JsString::new();
                for (k, step) in path.iter().chain([&next]).enumerate() {
                    if k > 0 {
                        text.push_str(" after ");
                    }
                    text.push_js(step);
                }
                return Some(js!("\"after\" makes a cycle (", text, ")"));
            }
            if seen.contains(next) || !by_name.contains_key(next) {
                continue;
            }
            seen.insert(next);
            let mut longer = path.clone();
            longer.push(next);
            paths.push(longer);
        }
    }
    None
}

/// `withExits`: the default in place of an unset exit bound, and `daemon.set` when the file
/// sets either.
pub(crate) fn with_exits(policy: &mut Object) {
    let Some(daemon) = policy.get("daemon").and_then(Value::as_object) else {
        return;
    };
    let mut daemon = daemon.clone();
    let mut set = Object::new();
    let mut any = false;
    for (key, default) in [("idleExitMinutes", 60), ("unusedExitMinutes", 30)] {
        let given = daemon
            .get(key)
            .is_some_and(|v| !matches!(v, Value::Real(x) if x.is_nan()));
        if !given {
            daemon.insert(key, Value::Int(default));
        }
        set.insert(key, given);
        any |= given;
    }
    if any {
        daemon.insert("set", set);
    }
    policy.insert("daemon", daemon);
}
