//! A failure's fingerprint and summary, and its stored text's id
//! (`test/contracts/keys/failure-vectors.ts`).

use crate::Outcome;
use crate::input::{int, text, texts};
use squeal_json::{Value, object};
use squeal_keys::failure::{
    Cause, CheckError, Phase, SourceLocation, describe_failure, failure_text,
};
use squeal_keys::volatile::{TempRoots, VtPattern};

pub fn reproduce(kind: &str, input: &Value) -> Outcome {
    let output = match kind {
        "describeFailure" => {
            let roots = TempRoots::new(&texts(&input["tempRoots"]));
            let errors: Vec<CheckError> = errors(input).iter().map(check_error).collect();
            let fallback = location(&input["fallback"]);
            // The vectors strip the same under either Node's pattern (review wave 1 B4): read
            // under both, and a difference is no reproduction.
            let [node22, node24_21] = [VtPattern::Node22, VtPattern::Node24_21]
                .map(|vt| describe_failure(&roots, vt, &errors, fallback.as_ref()));
            if node22 != node24_21 {
                return Some(object! { "patterns differ" => format!("{node22:?} {node24_21:?}") });
            }
            object! { "fingerprint" => node22.fingerprint, "summary" => node22.summary }
        }
        "failureText" => {
            let stored = failure_text(input["summary"].as_js_str(), errors(input));
            match stored {
                None => object! { "id" => Value::Null, "row" => Value::Null },
                Some(row) => object! {
                    "id" => &row.id,
                    "row" => object! { "id" => &row.id, "summary" => row.summary, "errors" => row.errors },
                },
            }
        }
        _ => return None,
    };
    Some(output)
}

fn errors(input: &Value) -> &[Value] {
    input["errors"].as_array().expect("errors")
}

fn location(value: &Value) -> Option<SourceLocation> {
    (!value.is_null()).then(|| SourceLocation {
        path: text(value, "path").to_owned(),
        line: int(value, "line"),
        column: int(value, "column"),
    })
}

fn optional(value: &Value, field: &str) -> Option<String> {
    value[field].as_str().map(str::to_owned)
}

fn check_error(value: &Value) -> CheckError {
    let causes = value["causes"].as_array().map_or_else(Vec::new, |causes| {
        causes
            .iter()
            .map(|c| Cause {
                message: text(c, "message").to_owned(),
                code: optional(c, "code"),
            })
            .collect()
    });
    let phase = value["phase"].as_str().map(|phase| match phase {
        "load" => Phase::Load,
        "after-tests" => Phase::AfterTests,
        "setup" => Phase::Setup,
        other => panic!("phase {other}"),
    });
    CheckError {
        name: text(value, "name").to_owned(),
        message: text(value, "message").to_owned(),
        location: location(&value["location"]),
        diff: optional(value, "diff"),
        code: optional(value, "code"),
        causes,
        phase,
        recorder: optional(value, "recorder"),
    }
}
