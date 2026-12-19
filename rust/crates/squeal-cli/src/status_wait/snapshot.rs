//! Read and format one snapshot. Never read a second time just to print `--full`.
use super::{Io, Options};
use crate::{
    VERSION,
    status::{pinned_node, wall_ms},
};
use squeal_json::{JsString, Value};
use squeal_keys::volatile::{TempRoots, VtPattern};
use squeal_states::{Collation, FingerprintRules};
use squeal_status::{
    ImportsDetail, Request,
    open::{self, ReadsOwned},
    text,
};
use squeal_store::repos::wait_consumer;

pub(super) fn read(io: &Io<'_>, opts: &Options) -> Value {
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
    let tmp = std::env::temp_dir();
    let real = tmp.canonicalize().unwrap_or_else(|_| tmp.clone());
    let owned = ReadsOwned {
        now: request.now,
        wall_ms: wall,
        shell: &wait_consumer(io.env),
        collation: &Collation::from_env(io.env),
        policies: &Default::default(),
        fingerprint: &FingerprintRules {
            roots: TempRoots::new(&[
                tmp.to_string_lossy().into_owned(),
                real.to_string_lossy().into_owned(),
                "/tmp".into(),
            ]),
            vt: VtPattern::Node24_21,
        },
        version: VERSION,
        imports: if opts.full || !opts.paths.is_empty() {
            ImportsDetail::All
        } else {
            ImportsDetail::Newest
        },
    };
    Value::Object(open::read_status(&request, &owned))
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
