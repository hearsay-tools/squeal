//! The plan's sections for runners, lint, containers, slow groups and warm-up
//! (`src/cli/setup/format.ts`).

use squeal_json::Value;

use super::super::{list, s, strings, yes};
use super::{exclude_keys, some, t};

/// D3 "Slow tests and build-output tests": each group, its evidence and its default.
pub(super) fn slow_lines(slow: &Value) -> Vec<String> {
    let mut lines = vec!["Slow groups:".to_owned()];
    let groups = list(&slow["groups"]);
    if groups.is_empty() {
        lines.push("  none found".to_owned());
    }
    for group in groups {
        let declared = yes(&group["declaredSlow"]);
        // Row 005-70: an exclude candidate's default is its runners' `exclude`, never slow.
        let exclude = if declared {
            None
        } else {
            some(group, "exclude")
        };
        // Row 005-161: setup's suggested answer; `--slow none` declines it.
        let slow_default = if yes(&group["defaultSlow"]) {
            "setup suggests slow; --slow none keeps it unmarked"
        } else {
            "setup suggests not slow"
        };
        // Row 005-147: a partial exclude is offered, not taken by default.
        let by_default = match exclude {
            None => slow_default.to_owned(),
            Some(e) if list(&e["kept"]).is_empty() => {
                format!("default excluded ({})", exclude_keys(e))
            }
            Some(e) => {
                let globs = strings(&e["globs"]);
                format!(
                    "{slow_default}; {} name{} a build output, offered for {}, default kept",
                    globs.join(", "),
                    if globs.len() == 1 { "s" } else { "" },
                    exclude_keys(e)
                )
            }
        };
        lines.push(format!(
            "  {} ({} files): {}",
            t(&group["dir"]),
            list(&group["files"]).len(),
            strings(&group["reasons"]).join("; ")
        ));
        for o in list(&group["buildOutputs"]) {
            let evidence: Vec<String> = list(&o["evidence"])
                .iter()
                .map(|e| t(&e["detail"]))
                .collect();
            lines.push(format!(
                "    tests build output {}{}: {}",
                t(&o["path"]),
                if yes(&o["exists"]) {
                    ""
                } else {
                    " (not built here)"
                },
                evidence.join("; ")
            ));
        }
        let inputs = strings(&group["declaredInputs"]).join(", ");
        lines.push(format!(
            "    {}; inputs: {}",
            if declared {
                "declared slow".to_owned()
            } else {
                format!("not declared slow; {by_default}")
            },
            if inputs.is_empty() { "none" } else { &inputs }
        ));
    }
    for script in list(&slow["unresolvedScripts"]) {
        lines.push(format!("  not resolved statically: {}", t(script)));
    }
    lines
}

/// The plugin Antigravity's config disables (spec 024 D6, `ANTIGRAVITY_DISABLED`).
const ANTIGRAVITY_DISABLED: &str = "the Squeal plugin is disabled in ~/.gemini/config/config.json (agy plugin enable squeal enables it)";

/// One harness: where it stands, then why its plugin does not run or how to install it.
pub(super) fn harness_lines(h: &Value) -> Vec<String> {
    let plugin = some(h, "plugin");
    let on_path = yes(&h["onPath"]);
    let mut lines = vec![format!(
        "  {}: {}, {}",
        t(&h["id"]),
        if on_path {
            "on the PATH"
        } else {
            "not on the PATH"
        },
        plugin.map_or_else(
            || "plugin not installed".to_owned(),
            |p| format!("plugin {} ({})", t(&p["version"]), t(&p["scope"]))
        )
    )];
    if plugin.is_some_and(|p| yes(&p["disabled"])) {
        lines.push(format!("    disabled: {ANTIGRAVITY_DISABLED}"));
    }
    if on_path && plugin.is_none() {
        lines.extend(
            list(&h["installCommands"])
                .iter()
                .map(|c| format!("    install: {}", t(c))),
        );
    }
    lines
}

/// A project of a runner, with its notes: no test files, and the command that would seed it.
fn seeded(by: &str, p: &Value) -> String {
    let mut notes = Vec::new();
    if matches!(p.get("testFiles"), Some(Value::Int(0))) {
        notes.push("0 test files".to_owned());
    }
    if s(&p["source"]) == "seed" {
        notes.push(format!("squeal {by} would seed it"));
    }
    if notes.is_empty() {
        t(&p["name"])
    } else {
        format!("{} ({})", t(&p["name"]), notes.join("; "))
    }
}

/// The runners found, each seeded project's notes, then what the config leaves out or runs twice.
pub(super) fn runner_lines(runners: &Value) -> Vec<String> {
    let pytest = list(&runners["pytest"]);
    let jest = list(&runners["jest"]);
    let mut found = Vec::new();
    if yes(&runners["vitest"]) {
        let projects = strings(&runners["vitestProjects"]);
        found.push(if projects.is_empty() {
            "Vitest".to_owned()
        } else {
            format!("Vitest (projects {})", projects.join(", "))
        });
    }
    found.extend(
        list(&runners["nodeTest"])
            .iter()
            .map(|p| format!("node:test {}", seeded("init", p))),
    );
    found.extend(
        pytest
            .iter()
            .map(|p| format!("pytest {}", seeded("setup", p))),
    );
    found.extend(jest.iter().map(|p| format!("Jest {}", seeded("setup", p))));
    let mut lines = vec![format!(
        "Runners: {}",
        if found.is_empty() {
            "none found".to_owned()
        } else {
            found.join(", ")
        }
    )];
    for p in pytest.iter().chain(jest) {
        lines.extend(
            list(&p["notes"])
                .iter()
                .map(|n| format!("  note: {}", t(n))),
        );
    }
    lines.extend(
        list(&runners["jestNotes"])
            .iter()
            .map(|n| format!("  note: {}", t(n))),
    );
    lines.extend(gap_lines(runners));
    lines
}

/// Row 005-147: the policy's `checks` groups, each with its kind and moment; none, no line.
pub(super) fn checks_lines(checks: &[Value]) -> Vec<String> {
    if checks.is_empty() {
        return Vec::new();
    }
    let text: Vec<String> = checks
        .iter()
        .map(|c| format!("{} ({}, at {})", t(&c["name"]), t(&c["kind"]), t(&c["at"])))
        .collect();
    vec![format!("Checks: {}", text.join(", "))]
}

/// The config files the lint line names per tool; `--plan --json` has them all.
const SHOWN_CONFIGS: usize = 3;

/// Row 005-147: whether lint runs, its tools, and what the worktree installed or configures.
pub(super) fn lint_lines(lint: Option<&Value>) -> Vec<String> {
    let Some(lint) = lint else {
        return Vec::new();
    };
    let detected = list(&lint["detected"]);
    let found: Vec<String> = detected
        .iter()
        .map(|d| {
            let files = strings(&d["configFiles"]);
            let shown = &files[..files.len().min(SHOWN_CONFIGS)];
            let more = files.len() - shown.len();
            let configs = if shown.is_empty() {
                String::new()
            } else if more == 0 {
                format!(", config {}", shown.join(", "))
            } else {
                format!(", config {}, and {more} more", shown.join(", "))
            };
            // Row 005-150: an installed linter with no config file says so.
            let state = if !yes(&d["installed"]) {
                "not installed"
            } else if configs.is_empty() {
                "installed (no config)"
            } else {
                "installed"
            };
            format!("{} {state}{configs}", t(&d["tool"]))
        })
        .collect();
    // Row 005-152: the configured tools installed run; the others are named not installed.
    let configured = strings(&lint["configuredTools"]);
    let installed: Vec<&str> = configured
        .iter()
        .copied()
        .filter(|tool| {
            detected
                .iter()
                .find(|d| s(&d["tool"]) == *tool)
                .is_some_and(|d| yes(&d["installed"]))
        })
        .collect();
    let tools = if installed.is_empty() {
        configured
    } else {
        installed
    };
    let state = if yes(&lint["enabled"]) {
        format!(
            "on for {}",
            if tools.is_empty() {
                "no tool".to_owned()
            } else {
                tools.join(", ")
            }
        )
    } else {
        "off".to_owned()
    };
    vec![format!("Lint: {state}; {}", found.join("; "))]
}

/// Row 005-152: each declared container target and whether this machine allows it.
pub(super) fn container_lines(plan: &Value) -> Vec<String> {
    let containers = list(&plan["containers"]);
    if containers.is_empty() {
        return Vec::new();
    }
    let where_ = some(plan, "containerConsentPath").map_or_else(|| "containers.json".to_owned(), t);
    let text: Vec<String> = containers
        .iter()
        .map(|c| {
            format!(
                "{} (image {}, {})",
                t(&c["name"]),
                t(&c["image"]),
                if yes(&c["consented"]) {
                    "allowed".to_owned()
                } else {
                    format!("not allowed in {where_}")
                }
            )
        })
        .collect();
    vec![format!("Containers: {}", text.join(", "))]
}

/// `vitestBelowRootReason` of `src/core/daemon/runner.ts`.
fn vitest_below_root_reason(dirs: &[&str]) -> String {
    format!(
        "Squeal loads Vitest from the root only, and the root has no Vitest config and no vitest in package.json. To run {}, add a root vitest.config.ts whose projects name {}, and vitest to the root package.json",
        if dirs.len() == 1 { "it" } else { "them" },
        dirs.join(", ")
    )
}

/// Rows 005-79 and 005-80: what the config leaves out or runs twice, each with its fix.
fn gap_lines(runners: &Value) -> Vec<String> {
    let mut lines = Vec::new();
    let below = strings(&runners["vitestBelowRoot"]);
    if !below.is_empty() {
        lines.push(format!(
            "  not run: Vitest in {}: {}",
            below.join(", "),
            vitest_below_root_reason(&below)
        ));
    }
    let left_out = &runners["nodeTestLeftOut"];
    lines.extend(
        list(&left_out["notes"])
            .iter()
            .map(|n| format!("  not run: {}", t(n))),
    );
    let templates = list(&left_out["templates"]);
    if !templates.is_empty() {
        lines.push("    nodeTest entries to complete by hand:".to_owned());
        let json = squeal_json::to_string_pretty(&left_out["templates"]);
        lines.extend(json.split('\n').map(|line| format!("    {line}")));
    }
    for overlap in list(&runners["pytestOverlaps"]) {
        let files = &overlap["testFiles"];
        lines.push(format!(
            "  run twice: {} test file{} that pytest projects \"{}\" and \"{}\" both select; to run each once, {}",
            t(files),
            if matches!(files, Value::Int(1)) { "" } else { "s" },
            t(&overlap["projects"][0]),
            t(&overlap["projects"][1]),
            t(&overlap["fix"])
        ));
    }
    lines
}

/// Row 005-80: the runs a warm-up makes, one per project and file, and the paths when fewer.
pub(super) fn warmup_line(warmup: &Value) -> String {
    let paths = match warmup.get("paths") {
        Some(paths) if paths != &warmup["testFiles"] => {
            format!(", one run per project and file ({} paths)", t(paths))
        }
        _ => String::new(),
    };
    // Row 005-147: Vitest's own listing counts the files; only no current result is a guess then.
    let estimated = match s(&warmup["source"]) {
        "store" => "",
        "vitest" => " (listed by Vitest; no daemon has run them here)",
        _ => " (estimated: no daemon has listed them)",
    };
    // Row 005-156: container projects' files the daemon has not listed are not among them.
    let targets = strings(&warmup["unlistedContainers"]);
    let unlisted = match some(warmup, "unlistedContainerFiles").and_then(Value::as_i64) {
        Some(n) if n > 0 => format!(
            "; plus {n} test file{} in unlisted container {} ({})",
            if n == 1 { "" } else { "s" },
            if targets.len() == 1 {
                "target"
            } else {
                "targets"
            },
            targets.join(", ")
        ),
        _ => String::new(),
    };
    format!(
        "Warm-up: runs all {} test files{paths}, {} without a current result{estimated}{unlisted}",
        t(&warmup["testFiles"]),
        t(&warmup["withoutCurrentResult"])
    )
}
