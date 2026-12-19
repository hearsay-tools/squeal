use super::{list, text};
use squeal_json::Value;
pub fn rerun(words: &[String], flag: &str, extra: Vec<String>) -> String {
    let mut out = vec!["squeal proof".to_owned()];
    let mut it = words.iter();
    while let Some(w) = it.next() {
        if w == "--json" {
            continue;
        }
        if flag == "--timeout" {
            if w == flag {
                it.next();
                continue;
            }
            if w.starts_with("--timeout=") {
                continue;
            }
        }
        out.push(squeal_text::words::shell_word(&w.into()).to_string());
    }
    for word in extra {
        out.push(flag.into());
        out.push(squeal_text::words::shell_word(&word.into()).to_string())
    }
    out.join(" ")
}
pub fn format(v: &Value) -> String {
    let mut lines = vec![format!(
        "squeal proof (case {}): base {}, HEAD {}",
        v["case"].as_str().unwrap_or("not decided"),
        &text(&v["base"])[..9],
        &text(&v["head"])[..9]
    )];
    for f in list(&v["files"]) {
        lines.push(format!(
            "{}: {}{}",
            text(&f["path"]),
            text(&f["verdict"]),
            f["reason"]
                .as_str()
                .map_or(String::new(), |r| format!(" ({r})"))
        ));
        for side in ["red", "green", "control"] {
            let s = &f[side];
            if s.is_null() {
                if let Some(why) = f[&*format!("{side}NotRun")].as_str() {
                    lines.push(format!("  {side}: not run ({why})"))
                }
                continue;
            }
            lines.push(format!("  {side}: {}", text(&s["end"])));
            for failure in list(&s["failures"]) {
                lines.push(format!(
                    "  {} [{}]\n    {}",
                    text(&failure["test"]),
                    text(&failure["kind"]),
                    text(&failure["text"])
                ))
            }
        }
    }
    for key in ["rerun", "withRerun", "sourceRerun"] {
        if let Some(cmd) = v[key].as_str() {
            lines.push(cmd.into())
        }
    }
    lines.join("\n")
}
