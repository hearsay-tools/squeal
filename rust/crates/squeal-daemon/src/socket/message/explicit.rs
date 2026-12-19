use super::{Value, args, array, invalid, io, run_files, selection, text};
use crate::socket::Explicit;

pub(super) fn encode(action: &Explicit) -> io::Result<Value> {
    Ok(match action {
        Explicit::Wake => array!["wake"],
        Explicit::Retries => array!["retries"],
        Explicit::Force(files) => {
            if !selection::valid(files, 1) {
                return Err(invalid());
            }
            array![
                "force",
                files
                    .iter()
                    .map(|f| array![&f.project, &f.path])
                    .collect::<Vec<_>>()
            ]
        }
        Explicit::Lint { group, paths } => array!["lint", group, paths.clone()],
    })
}

pub(super) fn decode(value: &Value) -> io::Result<Explicit> {
    match args(value)? {
        [op] if *op == "wake" => Ok(Explicit::Wake),
        [op] if *op == "retries" => Ok(Explicit::Retries),
        [op, files] if *op == "force" => Ok(Explicit::Force(run_files(files, 1)?)),
        [op, group, files] if *op == "lint" => {
            let group = text(group)?;
            if group.is_empty() || group.len() > 4096 {
                return Err(invalid());
            }
            let mut paths = Vec::new();
            for path in args(files)? {
                let name = text(path)?;
                if name.len() > 4096 || name.split('/').any(|p| matches!(p, "" | "." | "..")) {
                    return Err(invalid());
                }
                paths.push(name.to_owned());
            }
            Ok(Explicit::Lint {
                group: group.into(),
                paths,
            })
        }
        _ => Err(invalid()),
    }
}
