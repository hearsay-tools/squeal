use super::{Io, Value, list, number, text};
pub fn format(v: &Value, args: &[String], io: &Io<'_>) -> String {
    let base = &v["base"];
    let n = list(&v["functions"]).len();
    let what = if n == 0 {
        "No function changed".into()
    } else {
        format!("{n} changed function{}", if n == 1 { "" } else { "s" })
    };
    let mut states = vec![];
    for k in ["violation", "incomplete", "skipped", "accepted", "pass"] {
        if let Some(count) = v["counts"][k].as_i64().filter(|&n| n > 0) {
            states.push(format!(
                "{count} {k}{}",
                if k == "violation" && count > 1 {
                    "s"
                } else {
                    ""
                }
            ))
        }
    }
    let tally = if states.is_empty() {
        String::new()
    } else {
        format!(": {}", states.join(", "))
    };
    let mut lines = vec![format!(
        "Code gate: {}. {what} against {} (merge base {}){tally}.",
        text(&v["verdict"]),
        text(&base["ref"]),
        &text(&base["commit"])[..8]
    )];
    for f in list(&v["functions"])
        .iter()
        .filter(|f| f["state"] != "pass")
    {
        let mut measures = format!("CC {}", number(&f["complexity"]));
        let limit = number(&base["policy"]["complexityThreshold"]);
        if number(&f["complexity"]) > limit {
            measures.push_str(&format!(" over {limit}"))
        }
        if !f["crap"].is_null() {
            measures.push_str(&format!(
                ", coverage {}%, CRAP {}",
                (100. * number(&f["coverage"]["share"])).round(),
                number(&f["crap"])
            ))
        }
        let state = text(&f["state"]);
        let why = f["gap"]
            .as_str()
            .map_or(String::new(), |s| format!(": {s}"));
        lines.push(format!(
            "  {}:{}  {}  {measures}: {state}{why}",
            text(&f["path"]),
            number(&f["line"]),
            text(&f["qualifiedName"])
        ));
    }
    for u in list(&v["uncounted"]) {
        lines.push(format!("  {}: {}", text(&u["path"]), text(&u["reason"])))
    }
    for r in list(&v["runs"]) {
        for f in list(&r["failed"]) {
            lines.push(format!(
                "  {}: failed: {}",
                text(&f["path"]),
                super::strings(&f["tests"]).join("; ")
            ))
        }
    }
    let cli = squeal_status::harness::status_command(
        io.env,
        &std::env::current_exe().unwrap_or_default(),
    );
    lines.push(format!(
        "JSON report: {cli} code {} --json",
        args.iter()
            .map(|s| squeal_text::words::shell_word(&s.into()).to_string())
            .collect::<Vec<_>>()
            .join(" ")
    ));
    lines.join("\n")
}
