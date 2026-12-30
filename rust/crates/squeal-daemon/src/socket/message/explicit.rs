use super::{Value, args, array, invalid, io, run_files, selection, text};
use crate::socket::{Explicit, Kept};
use squeal_store::repos::TestFileRef;

/// A named wait moves up at most 50 readers (TS `SOURCE_PROMOTE_CAP`), and
/// asks after fewer.
const KEYED: usize = 64;
const MAX_KEY_BYTES: usize = 4096;

/// Bounded like a run's files, with a non-empty key each.
fn keyed_valid(files: &[(TestFileRef, String)]) -> bool {
    let refs = files.iter().map(|(f, _)| f.clone()).collect::<Vec<_>>();
    files.len() <= KEYED
        && selection::valid(&refs, 1)
        && files
            .iter()
            .all(|(_, k)| !k.is_empty() && k.len() <= MAX_KEY_BYTES && !k.contains('\0'))
}

/// No file is meaningful only as a release of catch-up.
fn moved_valid(files: &[(TestFileRef, String)], release: bool) -> bool {
    if files.is_empty() {
        return release;
    }
    keyed_valid(files)
}

fn keyed(files: &[(TestFileRef, String)]) -> Vec<Value> {
    files
        .iter()
        .map(|(f, key)| array![&f.project, &f.path, key])
        .collect()
}

fn from_keyed(value: &Value) -> io::Result<Vec<(TestFileRef, String)>> {
    let rows = args(value)?;
    // Reject an oversized array before copying its names.
    if rows.len() > KEYED {
        return Err(invalid());
    }
    rows.iter()
        .map(|row| {
            let [project, path, key] = args(row)? else {
                return Err(invalid());
            };
            Ok((
                TestFileRef::new(text(project)?, text(path)?),
                text(key)?.into(),
            ))
        })
        .collect()
}

fn group(value: &Value) -> io::Result<String> {
    let name = text(value)?;
    if name.is_empty() || name.len() > 4096 {
        return Err(invalid());
    }
    Ok(name.into())
}

pub(super) fn encode(action: &Explicit) -> io::Result<Value> {
    Ok(match action {
        Explicit::Wake(None) => array!["wake"],
        Explicit::Wake(Some(fast)) => array!["wake", *fast],
        Explicit::Keep(Kept::All { fast, force }) => array!["keep", *fast, *force],
        Explicit::Keep(Kept::Group(name)) => array!["keep-group", name],
        Explicit::Keep(Kept::Paths { group, paths }) => array!["keep-paths", group, paths.clone()],
        Explicit::Reserve(request) => array!["reserve", encode(&Explicit::Keep(request.clone()))?],
        Explicit::Claim(id) => array!["claim", id],
        Explicit::Page { revision, offset } => array!["page", *revision, i64::from(*offset)],
        Explicit::Warmup(revision) => array!["warmup", *revision],
        Explicit::Checkpoint {
            revision,
            withdrawals,
            fast,
            force,
        } => array!["checkpoint", *revision, *withdrawals, *fast, *force],
        Explicit::Retries => array!["retries"],
        Explicit::Stored => array!["stored"],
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
            array!["move-up", *revision, *release, keyed(files)]
        }
        Explicit::Holding { revision, files } => {
            if *revision < 0 || !keyed_valid(files) {
                return Err(invalid());
            }
            array!["holding", *revision, keyed(files)]
        }
        Explicit::Lists { revision } => {
            if *revision < 0 {
                return Err(invalid());
            }
            array!["lists", *revision]
        }
        Explicit::Lint { group, paths } => array!["lint", group, paths.clone()],
    })
}

pub(super) fn decode(value: &Value) -> io::Result<Explicit> {
    match args(value)? {
        [op] if *op == "wake" => Ok(Explicit::Wake(None)),
        [op, fast] if *op == "wake" => Ok(Explicit::Wake(Some(super::flag(fast)?))),
        [op, fast, force] if *op == "keep" => Ok(Explicit::Keep(Kept::All {
            fast: super::flag(fast)?,
            force: super::flag(force)?,
        })),
        [op, name] if *op == "keep-group" => Ok(Explicit::Keep(Kept::Group(group(name)?))),
        [op, value] if *op == "reserve" => {
            // No recursive envelope.
            if !matches!(
                args(value)?.first().and_then(Value::as_str),
                Some("keep" | "keep-group" | "keep-paths")
            ) {
                return Err(invalid());
            }
            let Explicit::Keep(request) = decode(value)? else {
                return Err(invalid());
            };
            Ok(Explicit::Reserve(request))
        }
        [op, id] if *op == "claim" => Ok(Explicit::Claim(group(id)?)),
        [op, rev, offset] if *op == "page" => Ok(Explicit::Page {
            revision: rev.as_i64().filter(|n| *n >= 0).ok_or_else(invalid)?,
            offset: offset
                .as_i64()
                .and_then(|n| n.try_into().ok())
                .ok_or_else(invalid)?,
        }),
        [op, rev] if *op == "warmup" => Ok(Explicit::Warmup(
            rev.as_i64().filter(|n| *n >= 0).ok_or_else(invalid)?,
        )),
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
        [op] if *op == "stored" => Ok(Explicit::Stored),
        [op, files] if *op == "force" => Ok(Explicit::Force(run_files(files, 1)?)),
        [op, files] if *op == "again" => Ok(Explicit::Again(run_files(files, 1)?)),
        [op, rev, release, files] if *op == "move-up" => {
            let revision = rev.as_i64().filter(|n| *n >= 0).ok_or_else(invalid)?;
            let release = super::flag(release)?;
            let moved = from_keyed(files)?;
            if !moved_valid(&moved, release) {
                return Err(invalid());
            }
            Ok(Explicit::MoveUp {
                revision,
                files: moved,
                release,
            })
        }
        [op, rev, files] if *op == "holding" => {
            let revision = rev.as_i64().filter(|n| *n >= 0).ok_or_else(invalid)?;
            let files = from_keyed(files)?;
            if !keyed_valid(&files) {
                return Err(invalid());
            }
            Ok(Explicit::Holding { revision, files })
        }
        [op, rev] if *op == "lists" => {
            let revision = rev.as_i64().filter(|n| *n >= 0).ok_or_else(invalid)?;
            Ok(Explicit::Lists { revision })
        }
        [op, group, files] if *op == "lint" || *op == "keep-paths" => {
            let group = self::group(group)?;
            let mut paths = Vec::new();
            for path in args(files)? {
                let name = text(path)?;
                if name.len() > 4096 || name.split('/').any(|p| matches!(p, "" | "." | "..")) {
                    return Err(invalid());
                }
                paths.push(name.to_owned());
            }
            if *op == "lint" {
                Ok(Explicit::Lint { group, paths })
            } else if paths.is_empty() || paths.len() > 1024 {
                Err(invalid())
            } else {
                Ok(Explicit::Keep(Kept::Paths { group, paths }))
            }
        }
        _ => Err(invalid()),
    }
}
