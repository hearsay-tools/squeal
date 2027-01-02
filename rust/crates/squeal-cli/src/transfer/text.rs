//! The two CLI summaries, including absolute-path exclusions and re-key provenance.
use super::*;
use squeal_ci::transfer::ImportCounts;
use squeal_sections::imports::{
    describe_differences, import_differences, parse_descriptor, source_label,
};

fn files(n: usize) -> String {
    format!("{n} test file{}", if n == 1 { "" } else { "s" })
}

pub(super) fn absolute_lines(left: &[Value]) -> Vec<String> {
    let mut lines = vec![];
    for item in left.iter().take(3) {
        let file = &item["testFile"];
        let project = file["project"].as_str().unwrap_or_default();
        let sep = if project.is_empty() { "" } else { ":" };
        let name = file["path"].as_str().unwrap_or_default();
        let path = item["path"].as_str().unwrap_or_default();
        lines.push(format!("left out {project}{sep}{name}: it holds the absolute path {path}, which an export does not write"));
    }
    if left.len() > 3 {
        lines.push(format!(
            "left out {} more for an absolute path",
            files(left.len() - 3)
        ));
    }
    lines
}

pub(super) fn exported(counts: &Value, file: &Path) -> Result<String, String> {
    let n = |field: &str| counts[field].as_i64().expect("export count") as usize;
    let absolute = n("absolute");
    let omitted = format!(
        "{} that {} an absolute path",
        files(absolute),
        if absolute == 1 { "holds" } else { "hold" }
    );
    if n("testFiles") == 0 {
        let why = if n("keyed") == 0 {
            "no test file of this worktree has a key yet: the daemon computes keys (squeal start)"
                .into()
        } else {
            let note = if absolute > 0 {
                format!("; {omitted} left out")
            } else {
                String::new()
            };
            format!(
                "none of the {} with a key has only passes and skips stored at it{note}",
                files(n("keyed"))
            )
        };
        return Err(format!("squeal export: {why}; wrote nothing"));
    }
    let mut left = vec![];
    for (field, reason) in [
        ("noKey", "with no current key"),
        ("noResult", "with no result at the key"),
        ("failed", "with a failure at the key"),
    ] {
        if n(field) > 0 {
            left.push(format!("{} {reason}", files(n(field))));
        }
    }
    if absolute > 0 {
        left.push(omitted);
    }
    let results = n("results");
    let mut line = format!(
        "Exported {}, {results} result{}, to {}.",
        files(n("testFiles")),
        if results == 1 { "" } else { "s" },
        file.display()
    );
    if !left.is_empty() {
        line.push_str(&format!("\nLeft out: {}.", left.join(", ")));
    }
    Ok(line)
}

pub(super) fn imported(
    bundle: &Value,
    c: &ImportCounts,
    here: bool,
    dry: bool,
    local: &[Value],
) -> String {
    let header = &bundle["header"];
    let n = files(bundle["testFiles"].as_array().unwrap().len());
    let verb = if dry {
        "Dry run, nothing written: would import"
    } else {
        "Imported"
    };
    let mut summary = format!(
        "{verb} {} results of {n} from {}",
        c.results,
        source_label(header)
    );
    if c.already_stored != 0 {
        summary.push_str(&format!(
            "; {} the store held at their keys already were left as they were",
            c.already_stored
        ));
    }
    summary.push('.');
    let mut added = vec![];
    for (n, item) in [
        (c.closures, "closure lists"),
        (c.observed, "observed entries"),
        (c.startup, "start-up lists"),
    ] {
        if n > 0 {
            added.push(format!("{n} {item}"));
        }
    }
    if !added.is_empty() {
        summary.push_str(&format!(
            "\nAdded where the store had none: {}.",
            added.join(", ")
        ));
    }
    let at = header["commit"]
        .as_js_str()
        .map_or_else(|| "an unborn commit".into(), |s| s.slice(0, 8).to_string());
    if !here {
        summary.push_str(&format!("\nKept at the exported keys: this repository does not hold commit {at}; fetch it and import again."));
    } else if c.rekeyed > 0 {
        summary.push_str(&format!(
            "\nRe-keyed {} of {n} to this worktree's closure lists and environment at {at}.",
            c.rekeyed
        ));
    }
    summary.push('\n');
    let comparisons = bundle["environments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let project = &e["project"];
            let name = if *project == "" {
                "Environment".to_owned()
            } else {
                format!("Environment of project {}", to_string(project))
            };
            let stored = local.iter().find(|l| l["project"] == *project);
            format!("{name}: {}", comparison(e, stored))
        })
        .collect::<Vec<_>>();
    summary.push_str(&comparisons.join("\n"));
    summary
}

fn comparison(export: &Value, local: Option<&Value>) -> String {
    let Some(local) = local else {
        // Only beside a known environment can results get the keys of this worktree (032-1427).
        return "none recorded for this worktree yet, so only results with exactly its keys count; run squeal start, and import again if results are still missing once squeal status shows the test files".into();
    };
    if export["hash"] == local["hash"] {
        return "equal to this worktree's".into();
    }
    let descriptor = |v: &Value| parse_descriptor(&to_string(&v["descriptor"]));
    let (Some(a), Some(b)) = (descriptor(export), descriptor(local)) else {
        return "differs from this worktree's; one side holds no record of its parts".into();
    };
    let differences = describe_differences(&a, &b)
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ");
    if import_differences(&a, &b).is_empty() {
        format!("equal to this worktree's for imported passes; {differences}")
    } else {
        format!("differs from this worktree's: {differences}")
    }
}
