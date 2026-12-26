//! Keep the command boundary explicit. Do not interpret arguments after the image or ID.
pub const MANAGED_LABEL: &str = "org.squeal.managed";
const MANAGED: &str = "--label=org.squeal.managed=true";

pub fn guarded(command: &str, options: &[&str], operands: &[&str]) -> Result<Vec<String>, String> {
    let first = operands.first().copied().unwrap_or_default();
    let valid = match command {
        "version" | "ps" => operands.is_empty(),
        "image inspect" | "rm" => matches!(operands, ["--", name] if !name.is_empty()),
        // One container and the image its target names.
        "inspect" => {
            matches!(operands, ["--", id, image] if !id.is_empty() && !image.is_empty())
        }
        "run" | "exec" => !first.is_empty() && !first.starts_with('-'),
        _ => false,
    };
    if !valid {
        return Err(format!(
            "squeal never runs docker {command} with these operands"
        ));
    }
    for &option in options {
        if !allowed(command, option) {
            return Err(format!("squeal never runs docker {command} with {option}"));
        }
    }
    if command == "run" {
        for required in ["--init", "--pull=never", "--user", "--mount", MANAGED] {
            if !options
                .iter()
                .any(|o| *o == required || o.split('=').next() == Some(required))
            {
                return Err(format!("squeal never runs docker run without {required}"));
            }
        }
    }
    Ok(command
        .split(' ')
        .chain(options.iter().copied())
        .chain(operands.iter().copied())
        .map(str::to_owned)
        .collect())
}

fn allowed(command: &str, option: &str) -> bool {
    match (command, option) {
        ("run", "--detach" | "--init" | "--pull=never" | "--entrypoint=sleep")
        | ("exec", "--interactive")
        | ("ps", "--all" | "--no-trunc")
        | ("rm", "--force") => return true,
        _ => {}
    }
    let Some((flag, value)) = option.split_once('=').filter(|(_, s)| !s.is_empty()) else {
        return false;
    };
    match (command, flag) {
        ("run", "--name" | "--network")
        | ("exec", "--workdir")
        | ("ps", "--filter")
        | ("version" | "image inspect" | "inspect" | "ps", "--format") => true,
        ("run" | "exec", "--env") => value.split_once('=').is_some_and(|(k, _)| !k.is_empty()),
        ("run", "--label") => value
            .split_once('=')
            .is_some_and(|(k, _)| k != MANAGED_LABEL || option == MANAGED),
        ("run", "--user") => value.split_once(':').is_some_and(|(u, g)| {
            [u, g]
                .iter()
                .all(|v| v.parse::<u32>().is_ok() && !v.starts_with('+'))
        }),
        ("run", "--mount") => {
            let value = value.strip_suffix(",readonly").unwrap_or(value);
            value
                .strip_prefix("type=bind,source=/")
                .and_then(|s| s.split_once(",target=/"))
                .is_some_and(|(s, t)| [s, t].iter().all(|p| !p.contains([',', '"', '\n', '\r'])))
        }
        _ => false,
    }
}
