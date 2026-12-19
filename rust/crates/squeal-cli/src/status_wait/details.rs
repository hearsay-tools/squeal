//! Selection details shared by the snapshot and wait renderers.
use super::*;
use squeal_text::words::{plural, shell_word};

pub(super) fn asked(a: &Answer, cmd: &str, lines: &mut Vec<String>) -> Vec<Value> {
    let mut entries = vec![];
    for (id, state) in &a.asked {
        if *state == "pending" {
            continue;
        }
        let Some(f) = a.selected.files.iter().find(|f| f.row.id() == *id) else {
            continue;
        };
        let pending = f.state != Validity::Current;
        let mut entry = f.row.test_file.json();
        insert(&mut entry, "pending", pending);
        if !pending {
            insert(
                &mut entry,
                "outcome",
                if f.verdict == Some("fail") {
                    "failed"
                } else {
                    "passed"
                },
            );
        }
        let path = &f.row.test_file.path;
        let arg = shell_word(&path.as_str().into());
        let tail = if pending { "; the run is pending" } else { "" };
        lines.push(format!("Run asked: {path} was {state} with nothing queued, so this wait asked its one run at these inputs, as `{cmd} retry {}` does{tail}.",arg.to_string_lossy()));
        entries.push(entry);
    }
    entries
}
pub(super) fn entry(f: &selection::File, status: &Value, cmd: &str) -> Value {
    let mut entry = f.row.test_file.json();
    insert(&mut entry, "state", f.state.as_str());
    if let Some(word) = f.verdict {
        insert(&mut entry, "verdict", word);
    }
    let path = &f.row.test_file.path;
    if matches!(f.state, Validity::Unknown | Validity::Stale) {
        let unknown = list(&status["unknownTestFiles"]["files"])
            .iter()
            .find(|v| v["testFile"] == f.row.test_file.json());
        let reason = unknown
            .and_then(|v| v["reason"].as_str())
            .unwrap_or("no reason was kept");
        let lead = if unknown.is_some_and(|v| yes(&v["ran"])) {
            "ran, nothing recorded"
        } else {
            "no result"
        };
        insert(&mut entry, "reason", format!("{lead}: {reason}"));
        if f.row.key.is_some() {
            let action = format!(
                "{cmd} retry {}",
                shell_word(&path.as_str().into()).to_string_lossy()
            );
            insert(&mut entry, "next", format!("`{action}` runs it once"));
            insert(&mut entry, "command", action);
        }
    } else if f.state == Validity::Pending {
        insert(
            &mut entry,
            "reason",
            f.row.pending.map_or("pending", |p| p.as_str()),
        );
    }
    entry
}

pub(super) fn classes(files: &[Value], lines: &mut Vec<String>) {
    for class in ["pending", "current", "stale", "unknown"] {
        let group = files
            .iter()
            .filter(|f| f["state"] == class)
            .collect::<Vec<_>>();
        if group.is_empty() {
            continue;
        }
        lines.push(format!(
            "{}{} ({}):",
            class[..1].to_uppercase(),
            &class[1..],
            group.len()
        ));
        for f in group {
            let label = if s(&f["project"]).is_empty() {
                String::new()
            } else {
                format!("{}: ", s(&f["project"]))
            };
            let word = f["verdict"].as_str().unwrap_or_else(|| s(&f["reason"]));
            let next = f["next"]
                .as_str()
                .map(|n| format!("; {n}"))
                .unwrap_or_default();
            lines.push(format!(
                "  {}: {label}{}{next}",
                plural(1., word),
                s(&f["path"])
            ));
        }
    }
}
