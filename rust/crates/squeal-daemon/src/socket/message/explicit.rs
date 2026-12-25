use super::{Value, args, array, invalid, io, run_files, selection, text};
use crate::socket::Explicit;
use squeal_store::repos::TestFileRef;

/// A named wait moves up at most 50 readers (TS `SOURCE_PROMOTE_CAP`).
const MOVE_UP: usize = 64;
const MAX_KEY_BYTES: usize = 4096;

/// Bounded like a run's files, with a non-empty key each. No file is
/// meaningful only as a release of catch-up.
fn moved_valid(files: &[(TestFileRef, String)], release: bool) -> bool {
    if files.is_empty() {
        return release;
    }
    let refs = files.iter().map(|(f, _)| f.clone()).collect::<Vec<_>>();
    files.len() <= MOVE_UP
        && selection::valid(&refs, 1)
        && files
            .iter()
            .all(|(_, k)| !k.is_empty() && k.len() <= MAX_KEY_BYTES && !k.contains('\0'))
}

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
        Explicit::Force(files) | Explicit::Again(files) => {
            if !selection::valid(files, 1) {
                return Err(invalid());
            }
            let forced = matches!(action, Explicit::Force(_));
            array![
                if forced { "force" } else { "again" },
                files
                    .iter()
                    .map(|f| array![&f.project, &f.path])
                    .collect::<Vec<_>>()
            ]
        }
        Explicit::MoveUp {
            revision,
            files,
            release,
        } => {
            if *revision < 0 || !moved_valid(files, *release) {
                return Err(invalid());
            }
            array![
                "move-up",
                *revision,
                *release,
                files
                    .iter()
                    .map(|(f, key)| array![&f.project, &f.path, key])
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
        [op, files] if *op == "again" => Ok(Explicit::Again(run_files(files, 1)?)),
        [op, rev, release, files] if *op == "move-up" => {
            let revision = rev.as_i64().filter(|n| *n >= 0).ok_or_else(invalid)?;
            let release = super::flag(release)?;
            let rows = args(files)?;
            // Reject an oversized array before copying its names.
            if rows.len() > MOVE_UP {
                return Err(invalid());
            }
            let mut moved = Vec::with_capacity(rows.len());
            for row in rows {
                let [project, path, key] = args(row)? else {
                    return Err(invalid());
                };
                moved.push((
                    TestFileRef::new(text(project)?, text(path)?),
                    text(key)?.into(),
                ));
            }
            if !moved_valid(&moved, release) {
                return Err(invalid());
            }
            Ok(Explicit::MoveUp {
                revision,
                files: moved,
                release,
            })
        }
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
