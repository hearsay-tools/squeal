use super::*;

fn more(lines: &mut Lines, count: i64, next: i64, named: bool) {
    if count == 0 {
        return;
    }
    let (indent, what) = match (named, count) {
        (false, _) => ("  ", ""),
        (true, 1) => ("    ", " test file"),
        _ => ("    ", " test files"),
    };
    lines.push(format!("{indent}… and {count} more{what}; --offset {next} lists the next page, or --limit lists more."));
}
fn cut_line(c: &Value, edits: bool) -> String {
    let from = display(&c["from"]);
    let name = match text(&c["kind"]) {
        "import-edge" => format!("import edge {from} -> {}", display(&c["to"])),
        "import-node" => format!(
            "import node {from}{}",
            if yes(&c["barrel"]) { " (barrel)" } else { "" }
        ),
        _ => format!("declared input \"{from}\""),
    };
    let mut saves = String::new();
    if edits {
        saves = format!(
            "{}, {} of the window's re-run seconds, ",
            secs(number(&c["savedEditSeconds"])),
            pct(number(&c["savedEditShare"]))
        );
    }
    format!(
        "{name}: saves {saves}{} per edit; {}; {}",
        secs(number(&c["savedPerEditSeconds"])),
        files(n(&c["testFiles"])),
        coverage(&c["byCoverage"])
    )
}
pub(super) fn cuts(r: &Value) -> Lines {
    let total = n(&r["totalCuts"]);
    if total == 0 {
        let none = if r["suite"]["testFiles"] == 0 {
            "Cuts: none evaluated (no automatic test file in the suite)."
        } else {
            "Cuts: none of the evaluated import edge, import node or declared input candidates drops a test file alone."
        };
        return vec![none.into()];
    }
    let edits = !r["window"].is_null();
    let title = if edits {
        "Cuts, by the seconds each alone saves over the window's edits (together they do not add up; --cut, --without-input and --group measure a combination):"
    } else {
        "Cuts, by the seconds each alone saves per edit of the files with the most reach (no edits are recorded):"
    };
    let mut lines = vec![title.into()];
    let offset = n(&r["offset"]);
    let list = items(&r["cuts"]);
    if list.is_empty() {
        lines.push(format!("  none at offset {offset} ({total} in all)."));
    }
    for (i, c) in list.iter().enumerate() {
        lines.push(format!(
            "  {}. {}",
            offset + i as i64 + 1,
            cut_line(c, edits)
        ));
    }
    more(
        &mut lines,
        n(&r["moreCuts"]),
        offset + list.len() as i64,
        false,
    );
    lines
}

fn named(f: &Value, offset: i64) -> Lines {
    let path = display(&f["path"]);
    let count = n(&f["testFiles"]);
    if count == 0 {
        return vec![format!(
            "{path}: no test file of the suite re-runs on an edit of it."
        )];
    }
    let cost = number(&f["editSeconds"]);
    let mut edits = format!("{} in the window", plural(n(&f["edits"]), "edit"));
    if cost != 0. {
        edits.push_str(&format!(
            " re-ran {}, {} of the window's re-run seconds",
            secs(cost),
            pct(number(&f["editShare"]))
        ));
    }
    let mut lines = vec![
        format!(
            "{path}: re-runs {} of the suite: {}, {}; {edits}",
            pct(number(&f["share"])),
            files(count),
            secs(number(&f["seconds"]))
        ),
        format!("  routes: {}", routes(f)),
        format!("  coverage: {}", coverage(&f["coverage"])),
    ];
    if !items(&f["cuts"]).is_empty() {
        lines.push("  cuts:".into());
        for c in items(&f["cuts"]) {
            lines.push(format!("    {}", cut_line(c, cost > 0.)));
        }
    }
    lines.push("  test files:".into());
    let tests = items(&f["tests"]);
    for t in tests {
        let project = text(&t["project"]);
        let name = display(&t["path"]);
        let prefix = if project.is_empty() {
            String::new()
        } else {
            format!("{project}: ")
        };
        let seconds = if t["seconds"].is_null() {
            "no recorded seconds".to_owned()
        } else {
            secs(number(&t["seconds"]))
        };
        let mechanisms = items(&t["mechanisms"])
            .iter()
            .map(|m| mechanism(text(m)))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!(
            "    {prefix}{name}  {seconds}  {mechanisms}  {}",
            state(text(&t["coverage"]))
        ));
    }
    if tests.is_empty() && offset > 0 {
        lines.push(format!(
            "    none at offset {offset} ({} in all).",
            files(count)
        ));
    }
    more(
        &mut lines,
        n(&f["moreTests"]),
        offset + tests.len() as i64,
        true,
    );
    lines
}

pub(super) fn sources(r: &Value) -> Lines {
    let offset = n(&r["offset"]);
    if let Some(list) = r["named"].as_array() {
        return list.iter().flat_map(|f| named(f, offset)).collect();
    }
    let edits = !r["window"].is_null() && n(&r["totalByEdits"]) > 0;
    let (list, total, rest, title) = if edits {
        (
            "byEdits",
            "totalByEdits",
            "moreByEdits",
            "Files, by seconds re-run over the window's edits:",
        )
    } else {
        let title = if r["window"].is_null() {
            "Files, by seconds one edit re-runs:"
        } else {
            "Files, by seconds one edit re-runs (no edit in the window changed a file a test re-runs on):"
        };
        ("files", "totalFiles", "moreFiles", title)
    };
    let total = n(&r[total]);
    let list = items(&r[list]);
    if total == 0 {
        return vec![format!("{title} none.")];
    }
    let mut lines = vec![title.into()];
    if list.is_empty() {
        lines.push(format!("  none at offset {offset} ({total} in all)."));
    }
    for (i, f) in list.iter().enumerate() {
        let reach = format!(
            "{}, {}, {} of the suite",
            files(n(&f["testFiles"])),
            secs(number(&f["seconds"])),
            pct(number(&f["share"]))
        );
        let mut detail = String::new();
        if edits {
            detail = format!(
                "{} re-ran {}, {} of the window's re-run seconds; ",
                plural(n(&f["edits"]), "edit"),
                secs(number(&f["editSeconds"])),
                pct(number(&f["editShare"]))
            );
        }
        lines.push(format!(
            "  {}. {}: {detail}one edit re-runs {reach}",
            offset + i as i64 + 1,
            display(&f["path"])
        ));
        lines.push(format!(
            "     routes: {}; coverage: {}",
            routes(f),
            coverage(&f["coverage"])
        ));
    }
    more(&mut lines, n(&r[rest]), offset + list.len() as i64, false);
    lines
}
