//! Whole-part withholding evidence and diagnostics (`032-26`).
mod evidence;
pub use evidence::*;
use squeal_json::{Value, object, quote};
use squeal_keys::js::sorted_unique;

pub fn withheld_of(lines: &[Value]) -> Option<Value> {
    let mut causes = vec![];
    let mut files = vec![];
    let mut unknown = false;
    for line in lines
        .iter()
        .filter(|l| items(&l["t"]).iter().any(|p| p == &""))
    {
        causes.push(
            line["c"]
                .as_str()
                .filter(|s| matches!(*s, "foreign" | "unhooked"))
                .unwrap_or("unknown"),
        );
        match line["f"].as_str() {
            None | Some("") => unknown = true,
            Some(f) => files.push(f),
        }
    }
    (!causes.is_empty()).then(|| {
        object! {
            "causes" => sorted_unique(causes),
            "files" => sorted_unique(files),
            "unknownFile" => unknown,
        }
    })
}
pub fn shown_name(name: &str) -> String {
    let control = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    if !name.chars().any(control) {
        return name.into();
    }
    let mut out = String::new();
    for c in quote(name).chars() {
        if control(c) {
            out.push_str(&format!("\\u{:04x}", c as u32))
        } else {
            out.push(c)
        }
    }
    out
}
pub fn withheld_line(w: &Value) -> String {
    let files = items(&w["files"]);
    let unknown = w["unknownFile"].as_bool() == Some(true);
    let mut shown: Vec<_> = files
        .iter()
        .take(3)
        .filter_map(Value::as_str)
        .map(shown_name)
        .collect();
    let them = if files.len() == 1 {
        shown.first().cloned().unwrap_or_default()
    } else {
        "those tests".into()
    };
    if files.len() > 3 {
        shown.push(format!("{} more", files.len() - 3));
    }
    if unknown {
        shown.push(
            if files.is_empty() {
                "a process tied to no known test file (such as a setup step)"
            } else {
                "a process tied to no known test file"
            }
            .into(),
        );
    }
    let who = match shown.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => shown.join(""),
    };
    let started = match items(&w["causes"]) {
        [c] if c == &"foreign" => {
            "started a process under another squeal ci record, which this recording cannot follow"
        }
        [c] if c == &"unhooked" => {
            "started a Worker whose NODE_OPTIONS runs a --require ahead of Squeal's hooks, which this recording cannot follow"
        }
        _ => "started a process this recording cannot follow",
    };
    let what = if files.is_empty() {
        "move that process or setup step out of the recorded command".into()
    } else if unknown {
        format!(
            "run {them} outside the recorded command, and move the other process or setup step out of it"
        )
    } else {
        format!("run {them} outside the recorded command")
    };
    format!("{who} {started}, so ci export can use no test file of this command; {what}")
}
pub fn name_of(file: &Value) -> String {
    let p = file["project"].as_str().unwrap_or_default();
    let path = file["path"].as_str().unwrap_or_default();
    if p.is_empty() {
        shown_name(path)
    } else {
        shown_name(&format!("{p}:{path}"))
    }
}
fn files(n: i64) -> String {
    format!("{n} test file{}", if n == 1 { "" } else { "s" })
}
pub fn withheld_lines(left: &[Value]) -> Vec<String> {
    let mut out: Vec<_> = left.iter().take(3).map(|file| {
        let name = name_of(file);
        format!("left out {name}: its recorded command started a process its recording could not follow")
    }).collect();
    if left.len() > 3 {
        out.push(format!(
            "left out {} more for the same reason",
            files((left.len() - 3) as i64)
        ));
    }
    out
}
fn count(c: &Value, k: &str) -> i64 {
    c[k].as_i64().unwrap_or_default()
}
fn left_out(c: &Value) -> String {
    let absolute = if count(c, "absolute") == 1 {
        "that holds an absolute path"
    } else {
        "that hold an absolute path"
    };
    [
        ("failed", "that failed in a shard"),
        ("unkeyed", "this checkout could not key"),
        ("uncertified", "whose inputs here are not what their shard read"),
        ("withheld", "whose recorded command started a process its recording could not follow (see ci record's log for details)"),
        ("ambiguous", "with two checks of one name"),
        ("inspector", "that loaded node:inspector beside a coverage provider"),
        ("unwatched", "whose node:inspector use could not be watched (as in a vmThreads pool)"),
        ("absolute", absolute),
        ("nodeTestLeftOut", "of node:test that no nodeTest entry here takes as its own run"),
    ].into_iter().filter_map(|(k, why)| {
        let n = count(c, k);
        (n > 0).then(|| format!("{} {why}", files(n)))
    }).collect::<Vec<_>>().join(", ")
}
pub fn counts_text(c: &Value, file: &str) -> String {
    let n = count(c, "results");
    let mut out = format!(
        "Exported {}, {n} result{}, to {file}.",
        files(count(c, "testFiles")),
        if n == 1 { "" } else { "s" }
    );
    let e = count(c, "endpoints");
    if e > 0 {
        out.push_str(&format!("\n{e} of them rest{} on inputs that nothing in their shard's command read, listed or wrote, certified by equal hashes at the command's start and end.",if e==1{"s"}else{""}));
    }
    let left = left_out(c);
    if !left.is_empty() {
        out.push_str(&format!("\nLeft out: {left}."));
    }
    out
}
pub fn nothing_text(c: &Value) -> String {
    let mut out = String::from("no test file to export");
    let left = left_out(c);
    if !left.is_empty() {
        out.push_str(&format!("; left out: {left}"));
    }
    out
}
