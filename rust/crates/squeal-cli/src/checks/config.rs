//! Only the loader's check problems belong here, and never its quoted input.
use squeal_policy::LoadedPolicy;

pub(super) fn intro(loaded: &LoadedPolicy, accepted: bool, command: &str) -> String {
    let check = format!("`{command} setup --check`");
    if loaded.unparsed
        && let Some(reason) = loaded.problems.first()
    {
        return format!(
            "Squeal cannot use squeal.config.json, so these are the default checks.\n\n\
             squeal.config.json: {}\nFix the file; {check} shows whether Squeal can use it.",
            shown(&reason.to_string_lossy())
        );
    }
    let rejected: Vec<_> = loaded
        .problems
        .iter()
        .filter_map(|problem| {
            let problem = problem.to_string_lossy();
            let path = problem.strip_prefix("unknown key ").unwrap_or(&problem);
            (path.starts_with("\"checks\"") || path.starts_with("\"checks["))
                .then(|| format!("  {}", shown(&problem)))
        })
        .collect();
    let first = if accepted {
        "The checks Squeal runs in this repository (squeal.config.json):"
    } else if rejected.is_empty() {
        "squeal.config.json declares no checks; these are the default checks."
    } else {
        "Squeal accepted no check in squeal.config.json, so these are the default checks."
    };
    if rejected.is_empty() {
        return first.to_owned();
    }
    format!(
        "{first}\n\nRejected in squeal.config.json, so Squeal does not run them:\n{}\n\
         Fix each in squeal.config.json; {check} shows what is still rejected.",
        rejected.join("\n")
    )
}

// Keep the reason (including the top-level Jest hint) and only a validated group suffix.
fn shown(problem: &str) -> String {
    if problem.starts_with("not valid JSON") {
        return "not valid JSON".into();
    }
    let Some((reason, rest)) = problem.split_once(", got ") else {
        return problem.to_owned();
    };
    if let Some((_, name)) = rest.rsplit_once("; group \"")
        && let Some(name) = name.strip_suffix("\" is left out")
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    {
        return format!("{reason}; group \"{name}\" is left out");
    }
    reason.to_owned()
}
