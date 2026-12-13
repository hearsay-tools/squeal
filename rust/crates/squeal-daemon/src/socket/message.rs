use super::{VERSION, invalid};
use squeal_json::{Value, array};
use squeal_store::repos::TestFileRef;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Explicit session inputs. Never derive Debug or include these in diagnostics.
#[derive(PartialEq, Eq)]
pub struct Settings {
    pub root: PathBuf,
    pub home: PathBuf,
    pub git: PathBuf,
    pub node: PathBuf,
    pub bundle: PathBuf,
    pub env: BTreeMap<OsString, OsString>,
}

/// One request per connection. `files` opts in to individual observations.
pub enum Request {
    Register {
        settings: Settings,
        replace: bool,
    },
    Status {
        root: PathBuf,
        files: bool,
    },
    Refresh {
        root: PathBuf,
        files: bool,
    },
    Run {
        root: PathBuf,
        files: Vec<TestFileRef>,
        promote_ms: u32,
    },
    Unregister {
        root: PathBuf,
    },
    Stats,
    Shutdown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    Busy,
    Unavailable,
    Invalid,
    NotRegistered,
    Conflict,
    TooLarge,
    Failed,
}

/// A service-owned, non-secret object or a closed error code. No error text on the wire.
pub type Reply = Result<Value, Refusal>;

pub trait Handler: Send + Sync + 'static {
    /// Check the deadline again before mutation. No waiting on another root's start.
    fn handle(&self, request: Request, deadline: Instant) -> Reply;
}

const MAX_MS: i64 = 120_000;

fn now_ms() -> io::Result<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_millis()
        .try_into()
        .map_err(|_| invalid())
}
fn positive_ms(ms: i64) -> io::Result<i64> {
    if !(1..=MAX_MS).contains(&ms) {
        return Err(invalid());
    }
    Ok(ms)
}
fn text(v: &Value) -> io::Result<&str> {
    v.as_str().filter(|s| !s.contains('\0')).ok_or_else(invalid)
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
    if pairs.len() > 2048 {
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
fn selection(v: &Value) -> io::Result<Vec<TestFileRef>> {
    let files = args(v)?;
    if !(1..=1024).contains(&files.len()) {
        return Err(invalid());
    }
    files
        .iter()
        .map(|file| {
            let [project, p] = args(file)? else {
                return Err(invalid());
            };
            let p = text(p)?;
            if p.split('/').any(|s| matches!(s, "" | "." | "..")) {
                return Err(invalid());
            }
            Ok(TestFileRef::new(text(project)?, p))
        })
        .collect()
}

// The tag is the first byte inside a request frame. It selects a bounded
// concurrency lane without parsing a possibly hostile JSON body on the desk.
pub(super) const REGISTER: u8 = 1;
pub(super) const STATUS: u8 = 2;
pub(super) const FILES: u8 = 3;
const REFRESH: u8 = 4;
const RUN: u8 = 5;
const UNREGISTER: u8 = 6;
pub(super) const STATS: u8 = 7;
pub(super) const SHUTDOWN: u8 = 8;

fn utf8(p: &Path) -> io::Result<&str> {
    p.to_str().ok_or_else(invalid)
}

impl Request {
    pub(super) fn encode(&self, clone: &str, token: &str, end: Instant) -> io::Result<(u8, Value)> {
        let expires = now_ms()?
            .checked_add(positive_ms(
                end.saturating_duration_since(Instant::now())
                    .as_millis()
                    .try_into()
                    .map_err(|_| invalid())?,
            )?)
            .ok_or_else(invalid)?;
        let (tag, params) = match self {
            Self::Register {
                settings: s,
                replace,
            } => {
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
                        *replace
                    ],
                )
            }
            Self::Status { root, files } => {
                (if *files { FILES } else { STATUS }, array![utf8(root)?])
            }
            Self::Refresh { root, files } => (REFRESH, array![utf8(root)?, *files]),
            Self::Run {
                root,
                files,
                promote_ms,
            } => (
                RUN,
                array![
                    utf8(root)?,
                    files
                        .iter()
                        .map(|f| array![&f.project, &f.path])
                        .collect::<Vec<_>>(),
                    i64::from(*promote_ms)
                ],
            ),
            Self::Unregister { root } => (UNREGISTER, array![utf8(root)?]),
            Self::Stats => (STATS, Value::Null),
            Self::Shutdown => (SHUTDOWN, Value::Null),
        };
        Ok((tag, array![1, VERSION, clone, token, expires, params]))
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
        let deadline = start + Duration::from_millis(positive_ms(ms)? as u64);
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
                    replace: flag(replace)?,
                },
                (STATUS | FILES, [root]) => Self::Status {
                    root: path(root)?,
                    files: tag == FILES,
                },
                (REFRESH, [root, files]) => Self::Refresh {
                    root: path(root)?,
                    files: flag(files)?,
                },
                (RUN, [root, files, ms]) => Self::Run {
                    root: path(root)?,
                    files: selection(files)?,
                    promote_ms: positive_ms(ms.as_i64().ok_or_else(invalid)?)? as u32,
                },
                (UNREGISTER, [root]) => Self::Unregister { root: path(root)? },
                _ => return Err(invalid()),
            },
        };
        Ok((request, deadline))
    }
}

const REFUSALS: [Refusal; 7] = [
    Refusal::Busy,
    Refusal::Unavailable,
    Refusal::Invalid,
    Refusal::NotRegistered,
    Refusal::Conflict,
    Refusal::TooLarge,
    Refusal::Failed,
];

pub(super) fn response(inc: &str, reply: Reply) -> Value {
    match reply {
        Ok(obj @ Value::Object(_)) => array![1, inc, true, obj],
        Ok(_) => response(inc, Err(Refusal::Failed)),
        Err(reason) => array![1, inc, false, reason as i64],
    }
}

pub(super) fn reply(token: &str, value: Value) -> io::Result<Reply> {
    let Value::Array(values) = value else {
        return Err(invalid());
    };
    let [v, inc, ok, data]: [Value; 4] = values.try_into().map_err(|_| invalid())?;
    if v != 1 || inc != token {
        return Err(invalid());
    }
    match (flag(&ok)?, data) {
        (true, obj @ Value::Object(_)) => Ok(Ok(obj)),
        (false, Value::Int(code)) => Ok(Err(*REFUSALS
            .iter()
            .find(|r| **r as i64 == code)
            .ok_or_else(invalid)?)),
        _ => Err(invalid()),
    }
}
