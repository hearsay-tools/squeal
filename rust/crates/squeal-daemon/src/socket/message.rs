mod explicit;
mod response;
mod settings;
use super::{MAX_WAIT, Request, VERSION, invalid, selection, transport};
pub(super) use response::{Expected, reply, response};
use squeal_hooks::Hook;
use squeal_json::{Value, array};
use squeal_store::repos::TestFileRef;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_WAIT_MS: i64 = MAX_WAIT.as_millis() as i64;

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
    if !crate::primitives::valid_token(id) {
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
/// A file below the root.
fn name(v: &Value) -> io::Result<String> {
    let name = text(v)?;
    if name.len() > 4096 || name.split('/').any(|p| matches!(p, "" | "." | "..")) {
        return Err(invalid());
    }
    Ok(name.to_owned())
}
fn flag(v: &Value) -> io::Result<bool> {
    v.as_bool().ok_or_else(invalid)
}
/// The last field, only when set: the number of a comparison at rest.
fn compared(v: &[Value]) -> io::Result<Option<i64>> {
    match v {
        [] => Ok(None),
        [n] => n.as_i64().filter(|n| *n > 0).map(Some).ok_or_else(invalid),
        _ => Err(invalid()),
    }
}
fn with_compared(mut fields: Value, rest: Option<i64>) -> Value {
    if let (Value::Array(fields), Some(rest)) = (&mut fields, rest) {
        fields.push(rest.into());
    }
    fields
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
const HOOK_OPEN: u8 = 11;
pub(super) const NATIVE: u8 = 12;
const REMOTE: u8 = 13;
const CHECKPOINT: u8 = 14;
const EXPLICIT: u8 = 15;
const INTEND: u8 = 16;
const BIND: u8 = 17;
const HISTORY_HOOK: u8 = 18;
const PINNED_OPEN: u8 = 19;
pub(super) const ABANDON: u8 = 20;
const RESUME: u8 = 21;

/// A call of a harness hook or plugin (`Request::hook_root`).
pub(super) fn hook(tag: u8) -> bool {
    matches!(
        tag,
        HOOK | HOOK_LIFECYCLE | HOOK_OPEN | NATIVE | INTEND | BIND | HISTORY_HOOK | PINNED_OPEN
    )
}

/// 032-384: the JS shapes are Pi and OpenCode only. Shell harnesses keep
/// tags 11 and 12.
fn js(harness: squeal_hooks::Harness) -> io::Result<()> {
    match harness {
        squeal_hooks::Harness::Pi | squeal_hooks::Harness::OpenCode => Ok(()),
        _ => Err(invalid()),
    }
}
fn epoch(v: &Value) -> io::Result<String> {
    let id = text(v)?;
    if !super::native::history(id) {
        return Err(invalid());
    }
    Ok(id.into())
}
/// An exact engine registration or History epoch, never either.
fn target(v: &Value) -> io::Result<String> {
    epoch(v).or_else(|_| registration(v))
}

fn utf8(p: &Path) -> io::Result<&str> {
    p.to_str().filter(|s| s.len() <= 4096).ok_or_else(invalid)
}

fn envelope<'a>(v: &'a Value, clone: &str, token: &str) -> io::Result<(i64, &'a Value)> {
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
    Ok((expires.as_i64().ok_or_else(invalid)?, params))
}

impl Request {
    pub(super) fn packet(&self, clone: &str, token: &str, end: Instant) -> io::Result<Vec<u8>> {
        self.packet_on(clone, token, end, false)
    }

    /// To the daemon that greeted with `version`.
    pub(super) fn packet_to(
        &self,
        version: &str,
        clone: &str,
        token: &str,
        end: Instant,
    ) -> io::Result<Vec<u8>> {
        let (tag, body) = self.body(clone, token, end, false)?;
        let Value::Array(mut body) = body else {
            return Err(invalid());
        };
        body[1] = version.into();
        transport::command(tag, &Value::Array(body))
    }

    pub(super) fn packet_on(
        &self,
        clone: &str,
        token: &str,
        end: Instant,
        private: bool,
    ) -> io::Result<Vec<u8>> {
        let (tag, body) = self.body(clone, token, end, private)?;
        transport::command(tag, &body)
    }

    fn body(
        &self,
        clone: &str,
        token: &str,
        end: Instant,
        private: bool,
    ) -> io::Result<(u8, Value)> {
        if !crate::primitives::valid_token(token) {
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
            Self::Resume { settings } => (RESUME, settings.params(Value::Null)?),
            Self::Register { settings, replace } => (
                REGISTER,
                settings.params(replace.as_deref().map(Value::from).unwrap_or(Value::Null))?,
            ),
            Self::Native { settings, op, hook } => (NATIVE, settings.params(op.encode(hook)?)?),
            Self::Intend { settings, hook } => (
                INTEND,
                settings.params(hook.encode().map_err(|_| invalid())?)?,
            ),
            Self::HookOpen {
                settings,
                hook,
                check,
            } => (HOOK_OPEN, settings.params(check.encode(settings, hook)?)?),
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
                rest,
            } => (REFRESH, array![utf8(root)?, registration, *files, *rest]),
            Self::Look {
                root,
                registration,
                names,
                waits,
            } => (
                REFRESH,
                array![utf8(root)?, registration, names.as_slice(), *waits],
            ),
            Self::Last {
                root,
                registration,
                names,
            } => (REFRESH, array![utf8(root)?, registration, names.as_slice()]),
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
            Self::Explicit {
                root,
                registration,
                action,
            } => (
                EXPLICIT,
                array![utf8(root)?, registration, explicit::encode(action)?],
            ),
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
            Self::Bind {
                settings,
                harness,
                phase,
            } => (BIND, settings.params(array![harness.name(), phase.name()])?),
            Self::HistoryHook { root, epoch, hook } => (
                HISTORY_HOOK,
                array![utf8(root)?, epoch, hook.encode().map_err(|_| invalid())?],
            ),
            Self::PinnedOpen { root, target, hook } => (
                PINNED_OPEN,
                array![utf8(root)?, target, hook.encode().map_err(|_| invalid())?],
            ),
            Self::Remote {
                root,
                registration,
                payload,
            } => (REMOTE, array![utf8(root)?, registration, payload.clone()]),
            Self::Checkpoint {
                root,
                registration,
                query: q,
            } => (
                CHECKPOINT,
                with_compared(
                    array![
                        utf8(root)?,
                        registration,
                        q.wait,
                        q.refresh,
                        q.selection,
                        q.analysis,
                        q.queue,
                        q.files.iter().cloned().collect::<Vec<_>>()
                    ],
                    q.rest,
                ),
            ),
            Self::Stats => (STATS, Value::Null),
            Self::Locate(root) => (STATS, array![utf8(root)?]),
            Self::Differs(settings) => (STATS, settings.params(Value::Null)?),
            Self::Shutdown => (SHUTDOWN, Value::Null),
            Self::Abandon => (ABANDON, Value::Null),
        };
        let body = array![1, VERSION, clone, token, expires, params];
        // One schema on both sides. Reject bad local inputs before connecting.
        // The clock went on meanwhile: a request whose time is over by now is a good one (032-1336).
        Self::decode_on(tag, &body, clone, token, private).map_err(|e| match now_ms() {
            Ok(now) if now >= expires => io::ErrorKind::TimedOut.into(),
            _ => e,
        })?;
        Ok((tag, body))
    }

    pub(super) fn decode(
        tag: u8,
        v: &Value,
        clone: &str,
        token: &str,
    ) -> io::Result<(Self, Instant)> {
        Self::decode_on(tag, v, clone, token, false)
    }

    pub(super) fn decode_on(
        tag: u8,
        v: &Value,
        clone: &str,
        token: &str,
        private: bool,
    ) -> io::Result<(Self, Instant)> {
        let (expires, params) = envelope(v, clone, token)?;
        let start = Instant::now();
        let ms = expires.checked_sub(now_ms()?).ok_or_else(invalid)?;
        let deadline = start + Duration::from_millis(deadline_ms(ms)? as u64);
        let request = match (tag, params) {
            (STATS, Value::Null) => Self::Stats,
            (SHUTDOWN, Value::Null) => Self::Shutdown,
            (ABANDON, Value::Null) => Self::Abandon,
            _ => match (tag, args(params)?) {
                (STATS, [root]) => Self::Locate(path(root)?),
                (STATS | RESUME | REGISTER | HOOK_OPEN | NATIVE | INTEND | BIND, fields) => {
                    settings::request(tag, fields, private)?
                }
                (STATUS | FILES, [root, reg]) => Self::Status {
                    root: path(root)?,
                    registration: registration(reg)?,
                    files: tag == FILES,
                },
                (REFRESH, [root, reg, names @ Value::Array(_), waits]) => Self::Look {
                    root: path(root)?,
                    registration: registration(reg)?,
                    names: args(names)?.iter().map(name).collect::<Result<_, _>>()?,
                    waits: flag(waits)?,
                },
                (REFRESH, [root, reg, names]) => Self::Last {
                    root: path(root)?,
                    registration: registration(reg)?,
                    names: args(names)?.iter().map(name).collect::<Result<_, _>>()?,
                },
                (REFRESH, [root, reg, files, rest]) => Self::Refresh {
                    root: path(root)?,
                    registration: registration(reg)?,
                    files: flag(files)?,
                    rest: flag(rest)?,
                },
                (
                    CHECKPOINT,
                    [
                        root,
                        reg,
                        wait,
                        refresh,
                        selection,
                        analysis,
                        queue,
                        files,
                        rest @ ..,
                    ],
                ) => {
                    let mut query = super::Checkpoint {
                        wait: flag(wait)?,
                        refresh: flag(refresh)?,
                        selection: flag(selection)?,
                        analysis: flag(analysis)?,
                        queue: flag(queue)?,
                        rest: compared(rest)?,
                        ..Default::default()
                    };
                    for raw in args(files)? {
                        query.files.insert(name(raw)?);
                    }
                    Self::Checkpoint {
                        root: path(root)?,
                        registration: registration(reg)?,
                        query,
                    }
                }
                (EXPLICIT, [root, reg, action]) => Self::Explicit {
                    root: path(root)?,
                    registration: registration(reg)?,
                    action: explicit::decode(action)?,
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
                (REMOTE, [root, reg, payload]) if super::remote::valid(payload) => Self::Remote {
                    root: path(root)?,
                    registration: registration(reg)?,
                    payload: payload.clone(),
                },
                (HOOK, [root, reg, payload]) => Self::Hook {
                    root: path(root)?,
                    registration: registration(reg)?,
                    hook: Hook::decode(payload).map_err(|_| invalid())?,
                },
                (HOOK_LIFECYCLE, [root, payload]) => Self::HookLifecycle {
                    root: path(root)?,
                    hook: Hook::decode_lifecycle(payload).map_err(|_| invalid())?,
                },
                (HISTORY_HOOK, [root, id, payload]) => {
                    let hook = Hook::decode(payload).map_err(|_| invalid())?;
                    js(hook.harness)?;
                    Self::HistoryHook {
                        root: path(root)?,
                        epoch: epoch(id)?,
                        hook,
                    }
                }
                (PINNED_OPEN, [root, pin, payload]) => {
                    let hook = Hook::decode_lifecycle(payload).map_err(|_| invalid())?;
                    js(hook.harness)?;
                    if !matches!(hook.action, squeal_hooks::Lifecycle::Open { .. }) {
                        return Err(invalid());
                    }
                    Self::PinnedOpen {
                        root: path(root)?,
                        target: target(pin)?,
                        hook,
                    }
                }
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
mod js_routes;
#[cfg(test)]
mod limits;
