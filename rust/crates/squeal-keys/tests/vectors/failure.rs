//! A failure's fingerprint and summary, and its stored text's id
//! (`test/contracts/keys/failure-vectors.ts`).

use crate::Outcome;
use crate::input::{int, text, texts};
use serde_json::{Value, json};
use squeal_keys::failure::{
    Cause, CheckError, Phase, SourceLocation, describe_failure, failure_text,
};
use squeal_keys::volatile::TempRoots;

pub fn reproduce(kind: &str, input: &Value) -> Outcome {
    let output = match kind {
        "describeFailure" => {
            let roots = TempRoots::new(&texts(&input["tempRoots"]));
            let errors: Vec<CheckError> = errors(input).iter().map(check_error).collect();
            let fallback = location(&input["fallback"]);
            let described = describe_failure(&roots, &errors, fallback.as_ref());
            json!({ "fingerprint": described.fingerprint, "summary": described.summary })
        }
        "failureText" => {
            let stored = failure_text(input["summary"].as_str(), errors(input));
            match stored {
                None => json!({ "id": null, "row": null }),
                Some(row) => json!({
                    "id": row.id,
                    "row": { "id": row.id, "summary": row.summary, "errors": row.errors },
                }),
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
