use super::{Value, args, array, invalid, io, run_files, selection, text};
use crate::socket::Explicit;

pub(super) fn encode(action: &Explicit) -> io::Result<Value> {
    Ok(match action {
        Explicit::Wake => array!["wake"],
        Explicit::Page { revision, offset } => array!["page", *revision, i64::from(*offset)],
        Explicit::Checkpoint {
            revision,
            withdrawals,
            fast,
            force,
        } => array!["checkpoint", *revision, *withdrawals, *fast, *force],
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
        Explicit::Backlog(files) => {
            if !selection::valid(files, 1) {
                return Err(invalid());
            }
            array![
                "backlog",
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
        [op, rev, offset] if *op == "page" => Ok(Explicit::Page {
            revision: rev.as_i64().filter(|n| *n >= 0).ok_or_else(invalid)?,
            offset: offset
                .as_i64()
                .and_then(|n| n.try_into().ok())
                .ok_or_else(invalid)?,
        }),
        [op, rev, withdrawals, fast, force] if *op == "checkpoint" => Ok(Explicit::Checkpoint {
            revision: rev.as_i64().filter(|n| *n >= 0).ok_or_else(invalid)?,
            withdrawals: withdrawals
                .as_i64()
                .filter(|n| *n >= 0)
                .ok_or_else(invalid)?,
            fast: super::flag(fast)?,
            force: super::flag(force)?,
        }),
        [op] if *op == "retries" => Ok(Explicit::Retries),
        [op, files] if *op == "force" => Ok(Explicit::Force(run_files(files, 1)?)),
        [op, files] if *op == "backlog" => Ok(Explicit::Backlog(run_files(files, 1)?)),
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
