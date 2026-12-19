//! Read and format one snapshot. Never read a second time just to print `--full`.
use super::{Io, Options, insert};
use crate::{
    VERSION,
    status::{pinned_node, wall_ms},
};
use squeal_json::{JsString, Value};
use squeal_states::Collation;
use squeal_status::{ImportsDetail, Request, text};

pub(super) fn read(io: &Io<'_>, opts: &Options, owner: Option<&Value>) -> Value {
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
    let imports = if opts.full || !opts.paths.is_empty() {
        ImportsDetail::All
    } else {
        ImportsDetail::Newest
    };
    let mut snapshot = squeal_status::status_json(&request, imports).0;
    // The pinned owner supplies a wall-clock heartbeat. The legacy row has
    // none, so its synthetic no-daemon standing no longer applies.
    if let Some(at) = owner.and_then(|sample| sample["heartbeat"].as_i64())
        && super::yes(&snapshot["available"])
    {
        insert(
            &mut snapshot,
            "daemon",
            squeal_json::object! {"state"=>"alive","lastHeartbeatAt"=>at},
        );
        if snapshot["outstanding"][0]["standing"]["kind"] == "no-daemon" {
            insert(&mut snapshot, "outstanding", Value::Array(vec![]));
        }
    }
    snapshot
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
