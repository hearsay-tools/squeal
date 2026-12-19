//! The fixed plugin's shell contract (`src/cli/codex/runtime.ts`).
use super::{paths, release, runtime, status, update};
use crate::Io;
use std::path::Path;

const USAGE: &str = "usage: squeal codex-runtime ensure --plugin-root <absolute> [--data <absolute>]
       squeal codex-runtime update --plugin-root <absolute> [--data <absolute>] [--tag squeal--v<version>] [--background]
       squeal codex-runtime status --plugin-root <absolute> [--data <absolute>] [--json]\n";

enum Action<'a> {
    Ensure,
    Update {
        tag: Option<&'a str>,
        background: bool,
    },
    Status {
        json: bool,
    },
}
struct Args<'a> {
    root: &'a Path,
    data: Option<&'a Path>,
    action: Action<'a>,
}
fn parse(args: &[String]) -> Result<Args<'_>, String> {
    let mut args = args.iter().map(String::as_str);
    let action = args.next().ok_or("expected ensure, update or status")?;
    if !matches!(action, "ensure" | "update" | "status") {
        return Err(format!("unknown action \"{action}\""));
    }
    let (mut root, mut data, mut tag) = (None, None, None);
    let (mut json, mut background) = (false, false);
    while let Some(arg) = args.next() {
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg, None), |(k, v)| (k, Some(v)));
        let mut value = || {
            inline
                .or_else(|| args.next())
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match (action, flag) {
            (_, "--plugin-root") => root = Some(Path::new(value()?)),
            (_, "--data") => data = Some(Path::new(value()?)),
            ("update", "--tag") => tag = Some(value()?),
            ("update", "--background") => background = true,
            ("status", "--json") => json = true,
            _ => return Err(format!("{action} takes no \"{arg}\"")),
        }
    }
    let root = root.ok_or_else(|| format!("{action} needs --plugin-root <absolute>"))?;
    for (flag, path) in [("--plugin-root", Some(root)), ("--data", data)] {
        if let Some(p) = path
            && !p.is_absolute()
        {
            return Err(format!(
                "{flag} takes an absolute path, not \"{}\"",
                p.display()
            ));
        }
    }
    if let Some(t) = tag
        && release::version(t).is_none()
    {
        return Err(format!("--tag takes squeal--v<version>, not \"{t}\""));
    }
    let action = match action {
        "status" => Action::Status { json },
        "update" => Action::Update { tag, background },
        _ => Action::Ensure,
    };
    Ok(Args { root, data, action })
}
pub(super) fn not_adapter(root: &Path) -> String {
    format!(
        "{} is not the fixed Squeal plugin for Codex: it has no hooks/hooks.json and seed/",
        root.display()
    )
}

pub(crate) fn command(args: &[String], io: &mut Io<'_>) -> u8 {
    let Args { root, data, action } = match parse(args) {
        Ok(parsed) => parsed,
        Err(e) => {
            let _ = write!(io.stderr, "squeal codex-runtime: {e}\n{USAGE}");
            return 2;
        }
    };
    let data = data.map_or_else(|| paths::runtime_data(io), Path::to_path_buf);
    if let Action::Status { json } = action {
        return status::run(root, &data, json, io);
    }
    if !paths::is_adapter_root(root) {
        let _ = writeln!(
            io.stderr,
            "squeal codex-runtime {}: {}",
            args[0],
            not_adapter(root)
        );
        return 1;
    }
    let Action::Update { tag, background } = action else {
        return runtime::ensure(root, &data, io);
    };
    let result = update::run(root, &data, tag, background, io);
    if background {
        return 0;
    }
    match result {
        Ok(text) => {
            let _ = writeln!(io.stdout, "{text}");
            0
        }
        Err(e) => {
            let _ = writeln!(io.stderr, "squeal codex-runtime update: {e}");
            1
        }
    }
}
