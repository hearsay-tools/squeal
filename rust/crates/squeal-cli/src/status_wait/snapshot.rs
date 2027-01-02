//! Read and format one snapshot. Never read a second time just to print `--full`.
use super::{Io, Options, live};
use crate::{
    VERSION,
    status::{pinned_node, wall_ms},
};
use squeal_json::{JsString, Value};
use squeal_states::Collation;
use squeal_status::{Daemon, ImportsDetail, Queue, Request, text};
use std::{io, path::Path};

/// What a daemon that runs told: `None` when its answer did not come.
pub(super) fn daemon(reply: Option<&Value>) -> Daemon {
    Daemon {
        heartbeat: reply.and_then(|r| r["heartbeat"].as_i64()),
        queue: reply.map_or(Queue::Untold, Queue::of),
        busy: false,
        // A daemon that answers leaves it out when there is none.
        unconfirmed: reply.map(|r| super::n(&r["unconfirmed"])),
        unlisted: reply.is_some_and(|r| r["total"] == 0i64),
    }
}

/// What a command knows of the daemon after a question that failed.
pub(super) fn unanswered(root: &Path, e: &io::Error) -> Daemon {
    let busy = live::lives(root, e);
    if busy || live::silent(e) {
        Daemon {
            busy,
            ..daemon(None)
        }
    } else {
        Daemon::default()
    }
}

pub(super) fn read(io: &Io<'_>, opts: &Options, daemon: &Daemon) -> Value {
    let wall = wall_ms();
    let request = Request {
        cwd: &io.cwd,
        now: crate::clock(io.env),
        wall_ms: wall,
        env: io.env,
        pinned_node: &pinned_node,
        home_dir: &squeal_presence::host::home_dir,
        uid: squeal_presence::host::uid(),
        version: VERSION,
    };
    let imports = ImportsDetail::of(opts.full, !opts.paths.is_empty());
    squeal_status::status_json_with_daemon(&request, imports, daemon).0
}

pub(super) fn render(io: &Io<'_>, status: &Value, opts: &Options, command: &JsString) -> String {
    let collation = Collation::from_env(io.env);
    let base = squeal_status::base_of(
        &status["worktreeRoot"]
            .as_js_str()
            .cloned()
            .unwrap_or_default(),
        &io.cwd,
    );
    let args = text::FormatOptions {
        now: crate::clock(io.env),
        command,
        full: opts.full,
        all_notes: opts.notes,
        base: Some(&base),
        locked: false,
        own: &VERSION.into(),
        zone: &squeal_text::zone::Local,
        collate: &|a: &JsString, b: &JsString| {
            collation.compare_utf16(
                &a.units().collect::<Vec<_>>(),
                &b.units().collect::<Vec<_>>(),
            )
        },
    };
    match text::format_status(status.as_object().unwrap(), &args) {
        Ok(s) => s.to_string_lossy().into_owned(),
        Err(e) => format!("squeal status: {e:?}\n"),
    }
}
