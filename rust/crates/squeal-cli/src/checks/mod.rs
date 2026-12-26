//! `squeal checks` (`src/cli/checks*.ts`, rows 032-288, 032-56, 032-256).
mod config;
mod containers;
mod lint;
mod store;

use crate::Io;
use squeal_json::Value;
use squeal_policy::{
    Kind, ResolvedGroup, SLOW_GROUP, TESTS_GROUP, facts::PolicyFacts, load_policy,
};
use squeal_store::layout::{find_worktree_root, resolve_common_dir};

pub(crate) fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    if let Some(arg) = args.first() {
        let _ = writeln!(
            io.stderr,
            "squeal checks: unknown argument \"{arg}\"\nUsage: squeal checks"
        );
        return 2;
    }
    let Some(root) = find_worktree_root(&io.cwd) else {
        let _ = writeln!(
            io.stderr,
            "squeal: {} is not inside a git worktree",
            io.cwd.display()
        );
        return 1;
    };
    let look = crate::status_wait::look::first(&root);
    look.lead(io.stdout);
    let loaded = load_policy(&root);
    let view = PolicyFacts::of(&root, &loaded).expect("settled groups have valid globs");
    let exe = std::env::current_exe().unwrap_or_default();
    let command = squeal_status::harness::status_command(io.env, &exe).to_string();
    let mut blocks = vec![config::intro(&loaded, view.checks(), &command)];
    let typed = loaded.typed();
    let policy = Value::Object(loaded.policy);
    let common = resolve_common_dir(&root).ok().flatten();
    let store = common
        .as_deref()
        .and_then(|dir| store::read(&root, dir, &view));
    let containers = containers::Containers::read(
        &root,
        common.as_deref().unwrap_or(&root),
        io,
        &policy,
        &view,
        store.as_ref(),
    );
    let lint = lint::Lint::read(&root, &policy);
    blocks.extend(group_blocks(
        &policy,
        &view,
        store.as_ref(),
        &containers,
        &lint,
        &command,
    ));
    if let Some(reason) = store.as_ref().and_then(|s| s.failed.text()) {
        blocks.push(format!("Test files unknown: {reason}"));
    }
    blocks.extend(lint.implicit(&command));
    blocks.extend(containers.line(&command));
    if !typed.coverage.enabled || !typed.complexity.enabled {
        let off = if !typed.coverage.enabled {
            "coverage"
        } else {
            "complexity"
        };
        blocks.push(format!("Quality gate (`{command} code --base <ref>`): {off} is off ({off}.enabled in squeal.config.json), so the gate reads no stored results and runs every test file it selects on the machine it is started on."));
    }
    blocks.push(not_covered(&policy, &view));
    let _ = writeln!(io.stdout, "{}", blocks.join("\n\n"));
    look.code(0)
}

fn group_blocks(
    policy: &Value,
    view: &PolicyFacts,
    store: Option<&store::StoreView>,
    containers: &containers::Containers,
    lint: &lint::Lint<'_>,
    command: &str,
) -> Vec<String> {
    let mut blocks = Vec::new();
    let marks = slow_marks(policy);
    for (index, group) in view.groups().iter().enumerate() {
        let counts = store
            .filter(|_| group.select_kind() != "lint")
            .map(|s| &s.counts[index]);
        let unlisted = &containers.unlisted[index];
        if group.name == TESTS_GROUP
            && view.checks()
            && unlisted.is_empty()
            && counts.is_some_and(|c| c.files == 0)
        {
            continue;
        }
        if group.name == SLOW_GROUP && marks.is_empty() {
            continue;
        }
        let entry = group.index.map_or(&Value::Null, |i| &policy["checks"][i]);
        let (selects, off) = match (group.index, entry.get("lint")) {
            (Some(i), Some(selector)) => lint.group(i, selector),
            _ => (selection(group, entry, &marks), None),
        };
        let mut lines = vec![group.name.to_string()];
        if let Some(description) = entry["description"].as_js_str() {
            lines.push(format!("  Description: {description}"));
        }
        lines.push(format!("  Selects: {selects}"));
        if let Some(count) = counts {
            let excluding = if unlisted.is_empty() {
                String::new()
            } else {
                format!(
                    " (excluding unlisted container projects: {})",
                    unlisted.join(", ")
                )
            };
            // A first part can be all that the store holds (032-560).
            let so_far = store
                .filter(|s| s.unlisted)
                .and_then(|s| s.revision)
                .map(|n| format!(" (revision {n} is not completely listed yet)"))
                .unwrap_or_default();
            lines.push(format!(
                "  Test files now: {}{excluding}{so_far}",
                count.files
            ));
        }
        lines.extend(schedule(group, command, off));
        if let Some(count) = counts.filter(|c| c.files > 0) {
            lines.push(last_result(count, store.and_then(|s| s.revision)));
        }
        blocks.push(lines.join("\n"));
    }
    blocks
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn names(value: &Value) -> String {
    list(value)
        .iter()
        .filter_map(Value::as_js_str)
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn slow_marks(policy: &Value) -> String {
    let include = &policy["slow"]["include"];
    let mut marks = Vec::new();
    if !list(include).is_empty() {
        marks.push(format!("slow.include {}", names(include)));
    }
    for kind in [Kind::NodeTest, Kind::Pytest] {
        for p in list(&policy[kind.key()]) {
            if p["slow"].as_bool() == Some(true) {
                marks.push(format!(
                    "{} entry \"{}\"",
                    kind.name(),
                    p["name"].as_js_str().unwrap()
                ));
            }
        }
    }
    marks.join("; ")
}

fn selection(group: &ResolvedGroup, entry: &Value, marks: &str) -> String {
    if group.name == SLOW_GROUP {
        return format!("test files marked slow: {marks}");
    }
    if group.index.is_none() {
        let except = if marks.is_empty() {
            ""
        } else {
            ", except those marked slow"
        };
        return format!("the test files no other check selects{except}");
    }
    let kind = [Kind::NodeTest, Kind::Pytest, Kind::Vitest]
        .into_iter()
        .find(|k| entry["runner"] == k.key())
        .expect("settled test group has a supported runner");
    let mut text = format!("{} test files", kind.name());
    if let Some(project) = entry["project"].as_js_str() {
        text.push_str(&format!(" of project \"{project}\""));
    }
    if let Some(tests) = entry.get("tests") {
        text.push_str(&format!(" matching {}", names(tests)));
    }
    text
}

fn schedule(group: &ResolvedGroup, command: &str, off: Option<&str>) -> Vec<String> {
    let run = format!("{command} run {}", group.name);
    let now = format!("`{run} --wait 60000`");
    let mut when = match group.at.as_str() {
        Some("edit") => "after each edit".into(),
        Some("pause") => {
            "between your turns: Squeal starts it when your turn ends, not after an edit".into()
        }
        Some("stop") => {
            "at Stop: Squeal starts it when you stop, and Stop waits for it, not after an edit"
                .into()
        }
        Some("commit") => {
            "when you commit: Squeal starts it when it sees a new commit, not after an edit".into()
        }
        _ => format!("only on request: Squeal does not start it; {now} does"),
    };
    if group.stop_requires && group.at != "stop" {
        when.push_str("; Stop waits for it");
    }
    let when = off.map_or(when, |reason| format!("never: {reason}"));
    let mut lines = vec![format!("  Runs: {when}")];
    if !group.after.is_empty() {
        let after = group
            .after
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!("  Starts after: {after}"));
    }
    if off.is_none() {
        lines.push(format!("  Run it now: {now}"));
    }
    if group.at == "manual" && group.select_kind() != "lint" {
        lines.push(format!("  Before a pull request: `{run} --base <ref> --wait` runs only the test files your changes since <ref> select; the check's other files wait for `{run}` or CI"));
    }
    lines
}

fn not_covered(policy: &Value, view: &PolicyFacts) -> String {
    // Only Vitest describes exclusions, and only when this project runs it.
    let globs: Vec<_> = list(&policy["vitest"]["exclude"])
        .iter()
        .filter_map(Value::as_js_str)
        .cloned()
        .collect();
    let excluded = if view.listing_runners().contains(&Kind::Vitest) && !globs.is_empty() {
        format!(
            ", the {}, which squeal.config.json excludes,",
            squeal_text::words::excluded_files_text(&globs)
        )
    } else {
        String::new()
    };
    format!(
        "Squeal does not cover typecheck, build{excluded} or any other test suite: run those yourself."
    )
}

fn last_result(count: &store::Counts, revision: Option<i64>) -> String {
    let at = revision
        .map(|n| format!(" at revision {n}"))
        .unwrap_or_default();
    let mut parts = vec![];
    if count.pass != 0 {
        parts.push(format!("{} pass", count.pass));
    }
    if count.fail != 0 {
        let verb = if count.fail == 1 { "fails" } else { "fail" };
        parts.push(format!("{} {verb}", count.fail));
    }
    if count.not_current != 0 {
        parts.push(format!("{} not current", count.not_current));
    }
    format!("  Last result{at}: {}", parts.join(", "))
}
