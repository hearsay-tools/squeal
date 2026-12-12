//! The texts of `src/core/status/test-frame.ts` status prints: a failure's location, and the
//! first frame in its check's own test file when it has one. `testFileFrame`, which reads the
//! frame from a stored stack, is the snapshot's (`KnownFailure.testFileFrame`).

use squeal_json::JsString;

use crate::js;
use crate::js::num;
use crate::work::focused_views::{SourceLocation, TestFileFrame};

/// `positionText(p)`: `<path>:<line>[:<column>]`.
fn position_text(path: &JsString, line: f64, column: Option<f64>) -> JsString {
    match column {
        None => js![path, ":", num(line)],
        Some(c) => js![path, ":", num(line), ":", num(c)],
    }
}

/// `locationText(location, frame)`: the location, then `, called from <frame>`.
pub fn location_text(location: &SourceLocation, frame: Option<&TestFileFrame>) -> JsString {
    let at = position_text(&location.path, location.line, Some(location.column));
    match frame {
        None => at,
        Some(f) => js![
            at,
            ", called from ",
            position_text(&f.path, f.line, f.column)
        ],
    }
}

/// `atText(location, frame)`: `at <location>[, called from <frame>]`.
pub fn at_text(location: &SourceLocation, frame: Option<&TestFileFrame>) -> JsString {
    js!["at ", location_text(location, frame)]
}
