//! The plan for a human (`src/cli/setup/format.ts`): one section per D3 step 2 fact, then what
//! is outdated. Reads the plan's JSON shape, the one `--plan --json` prints.

use squeal_json::Value;

mod sections;

use super::{list, s, strings, yes};
use sections::{
    checks_lines, container_lines, harness_lines, lint_lines, runner_lines, slow_lines, warmup_line,
};

/// `excludeKeys`: the keys a proposal writes, as the question and the plan name them.
pub(super) fn exclude_keys(proposal: &Value) -> String {
    let mut keys: Vec<String> = Vec::new();
    for into in list(&proposal["into"]) {
        let key = if s(&into["runner"]) == "vitest" {
            "vitest.exclude".to_owned()
        } else {
            format!("nodeTest \"{}\" exclude", t(&into["project"]))
        };
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    if keys.is_empty() {
        "no runner's exclude lists them".to_owned()
    } else {
        keys.join(" and ")
    }
}

/// A value as a JavaScript template literal prints it.
pub(super) fn t(v: &Value) -> String {
    match v {
        Value::String(text) => text.to_string_lossy().into_owned(),
        other => squeal_json::to_string(other),
    }
}

/// A present, non-null property (`?.` and `??`).
pub(super) fn some<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.get(key).filter(|x| !x.is_null())
}

/// `formatPlan`, with its final newline.
pub(super) fn text(plan: &Value) -> String {
    let mut lines = vec![
        format!("Squeal setup plan for {}", t(&plan["root"])),
        String::new(),
        "Harnesses:".to_owned(),
    ];
    for h in list(&plan["harnesses"]) {
        lines.extend(harness_lines(h));
    }
    lines.push(String::new());
    lines.extend(runner_lines(&plan["runners"]));
    lines.extend(checks_lines(list(&plan["checks"])));
    lines.extend(lint_lines(some(plan, "lint")));
    lines.extend(container_lines(plan));
    config_lines(&plan["config"], &mut lines);
    instruction_lines(plan, &mut lines);
    gate_lines(plan, &mut lines);
    lines.push(String::new());
    lines.extend(slow_lines(&plan["slow"]));
    // 004 D7 (task 004-81): suites Squeal does not cover; none excluded, no section.
    let excluded = strings(&plan["excluded"]["vitest"]);
    if !excluded.is_empty() {
        lines.push(String::new());
        lines.push("Not covered, excluded by squeal.config.json:".to_owned());
        for glob in excluded {
            lines.push(format!(
                "  Vitest test files matching {}",
                squeal_json::quote(glob)
            ));
        }
    }
    lines.push(String::new());
    lines.push(format!("Codex trust: {}", trust_text(&plan["codexTrust"])));
    lines.extend(codex_runtime_line(&plan["codexRuntime"]));
    lines.push(warmup_line(&plan["warmup"]));
    lines.push(String::new());
    let outdated = strings(&plan["outdated"]);
    if outdated.is_empty() {
        lines.push("Nothing is outdated.".to_owned());
    } else {
        lines.push("Outdated:".to_owned());
        lines.extend(outdated.iter().map(|line| format!("  {line}")));
    }
    format!("{}\n", lines.join("\n"))
}

fn config_lines(config: &Value, lines: &mut Vec<String>) {
    let state = if yes(&config["exists"]) {
        if yes(&config["tracked"]) {
            "exists, tracked by git".to_owned()
        } else {
            "exists, not tracked by git: commit it".to_owned()
        }
    } else {
        match some(config, "elsewhere") {
            None => "is missing".to_owned(),
            Some(other) => format!("is missing here; one is in {}", t(other)),
        }
    };
    lines.push(format!("Config: {} {state}", t(&config["path"])));
    lines.extend(
        list(&config["problems"])
            .iter()
            .map(|p| format!("  problem: {}", t(p))),
    );
}

fn instruction_lines(plan: &Value, lines: &mut Vec<String>) {
    lines.push(String::new());
    lines.push("Instruction files:".to_owned());
    let files = list(&plan["instructions"]);
    if files.is_empty() {
        lines.push("  none".to_owned());
    }
    for file in files {
        let aliases = strings(&file["aliases"]);
        let aliases = if aliases.is_empty() {
            String::new()
        } else {
            format!(" (also {})", aliases.join(", "))
        };
        let block = &file["block"];
        let block = match s(&block["state"]) {
            "absent" => "no Squeal block".to_owned(),
            "unterminated" => format!(
                "a Squeal block begins at line {} with no end: fix it by hand",
                t(&block["line"])
            ),
            state => format!(
                "Squeal block v{} at line {}, {state}",
                t(&block["version"]),
                t(&block["line"])
            ),
        };
        lines.push(format!(
            "  {}{aliases}: read by {}; {}",
            t(&file["path"]),
            strings(&file["harnesses"]).join(" and "),
            if yes(&file["exists"]) {
                block
            } else {
                "does not exist".to_owned()
            }
        ));
        let path = &file["path"];
        if let Some(m) = list(&plan["squealMentions"])
            .iter()
            .find(|m| &m["file"] == path)
        {
            lines.push(format!(
                "    Squeal already named outside the block, line {}: {}",
                t(&m["line"]),
                s(&m["text"]).trim()
            ));
        }
    }
}

fn gate_lines(plan: &Value, lines: &mut Vec<String>) {
    lines.push(String::new());
    lines.push("Gate lines:".to_owned());
    let gates = list(&plan["gates"]);
    if gates.is_empty() {
        lines.push("  none".to_owned());
    }
    for gate in gates {
        lines.push(format!("  {}: {}", t(&gate["id"]), s(&gate["text"]).trim()));
        lines.push(match some(gate, "proposed") {
            None => format!("    {}: reword it by hand", t(&gate["reason"])),
            Some(proposed) => format!("    reworded: {}", s(proposed).trim()),
        });
    }
    let mentions = list(&plan["mentions"]);
    if !mentions.is_empty() {
        lines.push("  The test command where it is no gate (not offered as edits):".to_owned());
        for m in mentions {
            lines.push(format!(
                "    {}:{}: {}",
                t(&m["file"]),
                t(&m["line"]),
                s(&m["text"]).trim()
            ));
        }
    }
}

fn trust_text(trust: &Value) -> String {
    let command = t(&trust["command"]);
    match s(&trust["state"]) {
        "trusted" => format!("all {} hooks of the plugin trusted", t(&trust["hooks"])),
        "untrusted" => format!(
            "{} of {} hooks of the plugin not trusted; {command} has Codex trust them",
            t(&trust["untrusted"]),
            t(&trust["hooks"])
        ),
        "unavailable" => format!("not read ({}); {command} checks it", t(&trust["reason"])),
        _ => format!("not checked; {command} checks it"),
    }
}

/// `codexRuntimeLine`: the plan's line, or none without a fixed plugin.
fn codex_runtime_line(fact: &Value) -> Vec<String> {
    let state = s(&fact["state"]);
    if state != "ready" && state != "not-ready" {
        return Vec::new();
    }
    let adapter = format!(
        "adapter {}",
        some(&fact["adapter"], "version").map_or_else(|| "unknown".to_owned(), t)
    );
    if state == "ready" {
        let check = some(&fact["lastCheck"], "failure").map_or_else(String::new, |f| {
            format!("; last update check failed ({})", t(f))
        });
        return vec![format!(
            "Codex runtime: {} ready ({adapter}){check}",
            t(&fact["runtime"])
        )];
    }
    vec![format!(
        "Codex runtime: not ready ({adapter}): {}; squeal setup prepares it",
        strings(&fact["problems"]).join("; ")
    )]
}
