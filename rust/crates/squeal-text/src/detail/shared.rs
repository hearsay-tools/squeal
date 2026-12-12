//! Shared results' two lines: Node (`nodeMismatchLines`, `src/core/status/node-mismatch.ts`,
//! spec 018 D19) and CI's key format (`squealMismatchLines`, `squeal-mismatch.ts`, D21). The
//! reads that make `shared` (`sharedOf`, `squealMismatchOf`) are `squeal-sections`'.

use squeal_json::{JsString, Value, quote_js};

use crate::decode::{Decoded, Fields, number, one_of, text};
use crate::js;
use crate::js::num;
use crate::words::plural;

/// `NodePin["state"]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinState {
    Pinned,
    None,
    Range,
    TooOld,
    Missing,
    Session,
}

/// `NodeMismatch`.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeMismatch {
    pub needed: JsString,
    pub daemon: JsString,
    pub pin: PinState,
    pub wanted: Option<JsString>,
    pub test_files: f64,
    pub imports: f64,
}

impl NodeMismatch {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        use PinState::*;
        let f = Fields::of(value, what)?;
        let (pin, wanted) = f.req("pin", |v, w| {
            let p = Fields::of(v, w)?;
            let state = p.req("state", |v, w| {
                one_of(
                    v,
                    w,
                    &[
                        ("pinned", Pinned),
                        ("none", None),
                        ("range", Range),
                        ("too-old", TooOld),
                        ("missing", Missing),
                        ("session", Session),
                    ],
                )
            })?;
            Ok((state, p.opt("wanted", text)?))
        })?;
        Ok(NodeMismatch {
            needed: f.req("needed", text)?,
            daemon: f.req("daemon", text)?,
            pin,
            wanted,
            test_files: f.req("testFiles", number)?,
            imports: f.req("imports", number)?,
        })
    }
}

/// `SquealBuild`.
#[derive(Debug, Clone, PartialEq)]
pub struct SquealBuild {
    pub version: JsString,
    pub key_format: f64,
}

impl SquealBuild {
    fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(SquealBuild {
            version: f.req("version", text)?,
            key_format: f.req("keyFormat", number)?,
        })
    }
}

/// `SquealMismatch`'s fields the line reads.
#[derive(Debug, Clone, PartialEq)]
pub struct SquealMismatch {
    pub ci: SquealBuild,
    pub here: SquealBuild,
    pub commit: JsString,
}

impl SquealMismatch {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(SquealMismatch {
            ci: f.req("ci", SquealBuild::decode)?,
            here: f.req("here", SquealBuild::decode)?,
            commit: f.req("commit", text)?,
        })
    }
}

/// `SharedStatus`'s fields the lines read.
#[derive(Debug, Clone, PartialEq)]
pub struct SharedStatus {
    pub node: Option<NodeMismatch>,
    pub squeal: Option<SquealMismatch>,
}

impl SharedStatus {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        f.req("ref", text)?;
        Ok(SharedStatus {
            node: f.opt("node", NodeMismatch::decode)?,
            squeal: f.opt("squeal", SquealMismatch::decode)?,
        })
    }
}

/// `nodeMismatchLines(shared, command)`.
pub fn node_mismatch_lines(shared: Option<&SharedStatus>, command: &JsString) -> Vec<JsString> {
    let Some(m) = shared.and_then(|s| s.node.as_ref()) else {
        return Vec::new();
    };
    let more = if m.imports > 1.0 {
        format!(" ({} imports differ only in Node)", num(m.imports))
    } else {
        String::new()
    };
    vec![js![
        "Shared results need Node ",
        m.needed,
        "; the daemon runs ",
        m.daemon,
        ", so ",
        plural(m.test_files, "imported test file"),
        " cannot count here",
        more,
        ". ",
        why_text(m, command),
        "."
    ]]
}

/// `whyText(m, command)`.
fn why_text(m: &NodeMismatch, command: &JsString) -> JsString {
    let restart = js![
        "restart the daemon (`",
        command,
        " stop`, then `",
        command,
        " start`)"
    ];
    let wanted = m.wanted.clone().unwrap_or_default();
    match m.pin {
        PinState::None => js![
            "The project pins no Node version: put ",
            bare(&m.needed),
            " in .node-version, then ",
            restart
        ],
        PinState::Range => js![
            "The project's Node pin ",
            JsString::from(quote_js(&wanted)),
            " is not one exact version: pin ",
            bare(&m.needed),
            " in .node-version or .nvmrc, then ",
            restart
        ],
        PinState::TooOld => js![
            "The project pins Node ",
            bare(&wanted),
            ", older than Squeal supports, so the daemon runs the session's Node: pin ",
            bare(&m.needed),
            " in .node-version or .nvmrc, then ",
            restart
        ],
        PinState::Missing => js![
            "The project pins Node ",
            bare(&wanted),
            ", which is not installed here: install it, then ",
            restart
        ],
        PinState::Session => js![
            "squeal.config.json sets \"node\": \"session\", so the daemon runs the session's Node: start the session on ",
            m.needed,
            ", or remove that setting to use the project's pin"
        ],
        PinState::Pinned if bare(&wanted) == bare(&m.daemon) => {
            "The daemon runs the project's pinned Node; CI recorded the results on another version: pin the same version in CI".into()
        }
        PinState::Pinned => js![
            "The project's pinned Node ",
            bare(&wanted),
            " is installed, but the daemon started on another: ",
            restart
        ],
    }
}

/// `bare(version)`: without its leading `v`.
fn bare(version: &JsString) -> JsString {
    if crate::detail::starts_with(version, "v") {
        crate::detail::slice_from(version, 1)
    } else {
        version.clone()
    }
}

/// `squealMismatchLines(shared, full)`: the one line, with the key formats when `full`.
pub fn squeal_mismatch_lines(shared: Option<&SharedStatus>, full: bool) -> Vec<JsString> {
    let Some(m) = shared.and_then(|s| s.squeal.as_ref()) else {
        return Vec::new();
    };
    let line = js![
        "CI results not used: CI ran Squeal ",
        m.ci.version,
        ", which records results in a different format than this Squeal (",
        m.here.version,
        "). They are used again when CI and this machine run releases with the same format."
    ];
    if !full {
        return vec![line];
    }
    vec![js![
        line,
        " CI's export of ",
        m.commit.slice(0, 8),
        " has key format ",
        num(m.ci.key_format),
        "; this Squeal's is ",
        num(m.here.key_format),
        "."
    ]]
}
