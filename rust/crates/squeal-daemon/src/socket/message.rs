mod response;
use super::{MAX_WAIT, Refusal, Reply, Request, Settings, VERSION, invalid, selection, transport};
pub(super) use response::{Expected, reply, response};
use squeal_hooks::Hook;
use squeal_json::{Value, array};
use squeal_store::repos::TestFileRef;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_WAIT_MS: i64 = MAX_WAIT.as_millis() as i64;
const MAX_ENV: usize = 2048;

fn now_ms() -> io::Result<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_millis()
        .try_into()
        .map_err(|_| invalid())
}
fn deadline_ms(ms: i64) -> io::Result<i64> {
    if !(1..=MAX_WAIT_MS).contains(&ms) {
        return Err(invalid());
    }
    Ok(ms)
}
fn text(v: &Value) -> io::Result<&str> {
    v.as_str().filter(|s| !s.contains('\0')).ok_or_else(invalid)
}
fn registration(v: &Value) -> io::Result<String> {
    let id = text(v)?;
    if id.len() != 32 || !id.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(invalid());
    }
    Ok(id.into())
}
fn path(v: &Value) -> io::Result<PathBuf> {
    let raw = text(v)?;
    if !Path::new(raw).is_absolute() || raw.len() > 4096 {
        return Err(invalid());
    }
    Ok(raw.into())
}
fn args(v: &Value) -> io::Result<&[Value]> {
    v.as_array().map(Vec::as_slice).ok_or_else(invalid)
}
fn flag(v: &Value) -> io::Result<bool> {
    v.as_bool().ok_or_else(invalid)
}
fn env(v: &Value) -> io::Result<BTreeMap<OsString, OsString>> {
    let mut vars = BTreeMap::new();
    let pairs = args(v)?;
    if pairs.len() > MAX_ENV {
        return Err(invalid());
    }
    for pair in pairs {
        let [k, v] = args(pair)? else {
            return Err(invalid());
        };
        let name = text(k)?;
        if name.is_empty()
            || name.contains('=')
            || vars.insert(name.into(), text(v)?.into()).is_some()
        {
            return Err(invalid());
        }
    }
    Ok(vars)
}
fn run_files(v: &Value, promote_ms: u32) -> io::Result<Vec<TestFileRef>> {
    let pairs = args(v)?;
    // Reject oversized arrays before allocating or copying their names.
    if !selection::FILE_COUNT.contains(&pairs.len()) {
        return Err(invalid());
    }
    let mut files = Vec::with_capacity(pairs.len());
    for pair in pairs {
        let [project, path] = args(pair)? else {
            return Err(invalid());
        };
        files.push(TestFileRef::new(text(project)?, text(path)?));
    }
    if !selection::valid(&files, promote_ms) {
        return Err(invalid());
    }
    Ok(files)
}

// The tag is the first byte inside a request frame. It selects a bounded
// concurrency lane without parsing a possibly hostile JSON body on the desk.
const REGISTER: u8 = 1;
pub(super) const STATUS: u8 = 2;
pub(super) const FILES: u8 = 3;
const REFRESH: u8 = 4;
const RUN: u8 = 5;
const UNREGISTER: u8 = 6;
pub(super) const STATS: u8 = 7;
pub(super) const SHUTDOWN: u8 = 8;
const HOOK: u8 = 9;
const HOOK_LIFECYCLE: u8 = 10;

fn utf8(p: &Path) -> io::Result<&str> {
    p.to_str().filter(|s| s.len() <= 4096).ok_or_else(invalid)
}

impl Request {
    pub(super) fn packet(&self, clone: &str, token: &str, end: Instant) -> io::Result<Vec<u8>> {
        if token.len() != 32 {
            return Err(invalid());
        }
        let now = now_ms()?;
        let remaining = end.saturating_duration_since(Instant::now());
        if remaining.as_millis() == 0 {
            return Err(io::ErrorKind::TimedOut.into());
        }
        // call() already checked MAX_WAIT before entering the codec.
        let expires = now
            .checked_add(remaining.as_millis() as i64)
            .ok_or_else(invalid)?;
        let (tag, params) = match self {
            Self::Register {
                settings: s,
                replace,
            } => {
                if s.env.len() > MAX_ENV
                    || s.env.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>()
                        > transport::MAX_REQUEST
                {
                    return Err(invalid());
                }
                let env = s
                    .env
                    .iter()
                    .map(|(k, v)| {
                        Ok(array![
                            k.to_str().ok_or_else(invalid)?,
                            v.to_str().ok_or_else(invalid)?
                        ])
                    })
                    .collect::<io::Result<Vec<_>>>()?;
                (
                    REGISTER,
                    array![
                        utf8(&s.root)?,
                        utf8(&s.home)?,
                        utf8(&s.git)?,
                        utf8(&s.node)?,
                        utf8(&s.bundle)?,
                        env,
                        replace.as_deref().map(Value::from).unwrap_or(Value::Null)
                    ],
                )
            }
            Self::Status {
                root,
                registration,
                files,
            } => (
                if *files { FILES } else { STATUS },
                array![utf8(root)?, registration],
            ),
            Self::Refresh {
                root,
                registration,
                files,
            } => (REFRESH, array![utf8(root)?, registration, *files]),
            Self::Run {
                root,
                registration,
                files,
                promote_ms,
            } => {
                if !selection::valid(files, *promote_ms) {
                    return Err(invalid());
                }
                (
                    RUN,
                    array![
                        utf8(root)?,
                        registration,
                        files
                            .iter()
                            .map(|f| array![&f.project, &f.path])
                            .collect::<Vec<_>>(),
                        i64::from(*promote_ms)
                    ],
                )
            }
            Self::Unregister { root, registration } => {
                (UNREGISTER, array![utf8(root)?, registration])
            }
            Self::Hook {
                root,
                registration,
                hook,
            } => (
                HOOK,
                array![
                    utf8(root)?,
                    registration,
                    hook.encode().map_err(|_| invalid())?
                ],
            ),
            Self::HookLifecycle { root, hook } => (
                HOOK_LIFECYCLE,
                array![utf8(root)?, hook.encode().map_err(|_| invalid())?],
            ),
            Self::Stats => (STATS, Value::Null),
            Self::Shutdown => (SHUTDOWN, Value::Null),
        };
        let body = array![1, VERSION, clone, token, expires, params];
        // One schema on both sides. Reject bad local inputs before connecting.
        Self::decode(tag, &body, clone, token)?;
        transport::command(tag, &body)
    }

    pub(super) fn decode(
        tag: u8,
        v: &Value,
        clone: &str,
        token: &str,
    ) -> io::Result<(Self, Instant)> {
        let [protocol, version, id, inc, expires, params] = args(v)? else {
            return Err(invalid());
        };
        if *protocol != 1
            || version.as_str() != Some(VERSION)
            || id.as_str() != Some(clone)
            || inc.as_str() != Some(token)
        {
            return Err(invalid());
        }
        let start = Instant::now();
        let ms = expires
            .as_i64()
            .ok_or_else(invalid)?
            .checked_sub(now_ms()?)
            .ok_or_else(invalid)?;
        let deadline = start + Duration::from_millis(deadline_ms(ms)? as u64);
        let request = match (tag, params) {
            (STATS, Value::Null) => Self::Stats,
            (SHUTDOWN, Value::Null) => Self::Shutdown,
            _ => match (tag, args(params)?) {
                (REGISTER, [root, home, git, node, bundle, vars, replace]) => Self::Register {
                    settings: Settings {
                        root: path(root)?,
                        home: path(home)?,
                        git: path(git)?,
                        node: path(node)?,
                        bundle: path(bundle)?,
                        env: env(vars)?,
                    },
                    replace: match replace {
                        Value::Null => None,
                        id => Some(registration(id)?),
                    },
                },
                (STATUS | FILES, [root, reg]) => Self::Status {
                    root: path(root)?,
                    registration: registration(reg)?,
                    files: tag == FILES,
                },
                (REFRESH, [root, reg, files]) => Self::Refresh {
                    root: path(root)?,
                    registration: registration(reg)?,
                    files: flag(files)?,
                },
                (RUN, [root, reg, files, ms]) => {
                    let promote_ms =
                        u32::try_from(ms.as_i64().ok_or_else(invalid)?).map_err(|_| invalid())?;
                    Self::Run {
                        root: path(root)?,
                        registration: registration(reg)?,
                        files: run_files(files, promote_ms)?,
                        promote_ms,
                    }
                }
                (HOOK, [root, reg, payload]) => Self::Hook {
                    root: path(root)?,
                    registration: registration(reg)?,
                    hook: Hook::decode(payload).map_err(|_| invalid())?,
                },
                (HOOK_LIFECYCLE, [root, payload]) => Self::HookLifecycle {
                    root: path(root)?,
                    hook: Hook::decode_lifecycle(payload).map_err(|_| invalid())?,
                },
                (UNREGISTER, [root, reg]) => Self::Unregister {
                    root: path(root)?,
                    registration: registration(reg)?,
                },
                _ => return Err(invalid()),
            },
        };
        Ok((request, deadline))
    }
}

#[cfg(test)]
mod limits;
