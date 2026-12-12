//! `src/core/state/check-name.ts`: how a check is named, and the name read back.

use squeal_json::JsString;
use squeal_keys::js::is_js_whitespace;

use crate::js;

/// A check's identity (`CheckId`): its kind, project and test file, and a test's full name.
#[derive(Debug, Clone, PartialEq)]
pub enum CheckId {
    Test {
        project: JsString,
        test_path: JsString,
        full_name: JsString,
    },
    File {
        project: JsString,
        test_path: JsString,
    },
    Setup {
        project: JsString,
        test_path: JsString,
    },
}

/// Printed after the path of a file-level check.
const FILE_LEVEL: &str = " (file-level)";

/// Printed after the `globalSetup` file of a setup check.
const GLOBAL_SETUP: &str = "(global setup)";

/// `formatCheck(check)`: `[project] path > describe > test`, `path (file-level)`,
/// `path (global setup)`; no prefix for the default project `""`.
pub fn format_check(check: &CheckId) -> JsString {
    let prefix = |project: &JsString| {
        if project.is_empty() {
            JsString::new()
        } else {
            js!["[", project, "] "]
        }
    };
    match check {
        CheckId::Setup { project, test_path } => {
            let path = if test_path.is_empty() {
                JsString::new()
            } else {
                js![test_path, " "]
            };
            js![prefix(project), path, GLOBAL_SETUP]
        }
        CheckId::Test {
            project,
            test_path,
            full_name,
        } => js![prefix(project), test_path, " > ", full_name],
        CheckId::File { project, test_path } => js![prefix(project), test_path, FILE_LEVEL],
    }
}

fn is_space(u: u16) -> bool {
    char::from_u32(u32::from(u)).is_some_and(is_js_whitespace)
}

/// `String#trim` and `trimEnd` on code units: every JavaScript whitespace is one unit.
fn trim(units: &[u16], start: bool) -> &[u16] {
    let end = units
        .iter()
        .rposition(|&u| !is_space(u))
        .map_or(0, |i| i + 1);
    let units = &units[..end];
    let from = if start {
        units
            .iter()
            .position(|&u| !is_space(u))
            .unwrap_or(units.len())
    } else {
        0
    };
    &units[from..]
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `parseCheck(name)`: the check a `formatCheck` name stands for; `None` for an empty name. The
/// path ends at the first `" > "`; a path alone, with or without `(file-level)`, is file-level.
pub fn parse_check(name: &JsString) -> Option<CheckId> {
    let all: Vec<u16> = name.units().collect();
    let name = trim(&all, true);
    if name.is_empty() {
        return None;
    }
    // `/^(?:\[([^\]]*)\] )?(.+)$/s`: `[^\]]*` stops at the first `]`, so that is the only
    // candidate, taken when `] ` and at least one more unit follow it.
    let close = (name[0] == u16::from(b'['))
        .then(|| name.iter().position(|&u| u == u16::from(b']')))
        .flatten();
    let (project, rest) = match close {
        Some(c) if name.get(c + 1) == Some(&u16::from(b' ')) && name.len() > c + 2 => {
            (&name[1..c], &name[c + 2..])
        }
        _ => (&name[..0], name),
    };
    let text = |units: &[u16]| JsString::from_utf16(units.to_vec());
    let project = text(project);
    let arrow = utf16(" > ");
    let split = rest.windows(3).position(|w| w == arrow.as_slice());
    let setup = utf16(GLOBAL_SETUP);
    let Some(split) = split else {
        if rest.ends_with(&setup) {
            let path = trim(&rest[..rest.len() - setup.len()], false);
            return Some(CheckId::Setup {
                project,
                test_path: text(path),
            });
        }
        let file_level = utf16(FILE_LEVEL);
        let path = rest.strip_suffix(file_level.as_slice()).unwrap_or(rest);
        return Some(CheckId::File {
            project,
            test_path: text(path),
        });
    };
    Some(CheckId::Test {
        project,
        test_path: text(&rest[..split]),
        full_name: text(&rest[split + 3..]),
    })
}
