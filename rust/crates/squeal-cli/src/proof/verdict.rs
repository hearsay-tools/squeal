//! Use the runner's error stage and class, never an assertion-looking message.
use super::{Args, Evidence, list, text};
use squeal_json::{Value, object};
use squeal_store::repos::TestFileRef;

pub const VERDICTS: [&str; 5] = [
    "proven",
    "not red",
    "red for another reason",
    "not green",
    "not comparable",
];
fn classify(e: &Value, accept: &[String]) -> &'static str {
    match e["phase"].as_str() {
        Some("load") => return "import",
        Some("setup") => return "setup",
        Some("after-tests") => return "hook",
        _ => (),
    }
    let name = text(&e["name"]);
    let code = text(&e["code"]);
    let engine = matches!(
        name.rsplit('.').next().unwrap(),
        "TypeError"
            | "ReferenceError"
            | "SyntaxError"
            | "RangeError"
            | "EvalError"
            | "URIError"
            | "NameError"
            | "UnboundLocalError"
            | "AttributeError"
            | "ImportError"
            | "ModuleNotFoundError"
            | "IndentationError"
            | "TabError"
    );
    let system = code.strip_prefix("ERR_").is_some_and(|s| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b == b'_' || b.is_ascii_uppercase() || b.is_ascii_digit())
    }) || code.strip_prefix('E').is_some_and(|s| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    });
    let kind = if e.get("loadAverage").is_some() || e["stage"] == "timeout" {
        "timeout"
    } else if e.get("stage").is_none() {
        return "unstaged";
    } else if e["stage"] == "hook" {
        "hook"
    } else if name == "AssertionError"
        || code == "ERR_ASSERTION"
        || e["assertionEvidence"].as_bool() == Some(true)
        || !e["diff"].is_null()
    {
        return "assertion";
    } else if e["stage"] == "body" && !engine && !system {
        "thrown"
    } else {
        "error"
    };
    if kind != "assertion" && accept.iter().any(|a| text(&e["message"]).contains(a)) {
        "thrown"
    } else {
        kind
    }
}
fn kinds(iter: impl Iterator<Item = &'static str>) -> &'static str {
    let mut result = "error";
    for k in iter {
        match k {
            "thrown" => result = k,
            "assertion" => {
                if result != "thrown" {
                    result = k
                }
            }
            _ => return k,
        }
    }
    result
}
fn failure(f: &Value, a: &Args) -> &'static str {
    kinds(
        list(&f["errors"])
            .iter()
            .map(|e| classify(e, &a.red_errors)),
    )
}
fn kind(e: &Evidence, a: &Args) -> &'static str {
    kinds(e.failures.iter().map(|f| failure(f, a)))
}
pub fn counts(e: &Evidence, a: &Args) -> bool {
    e.end == "fail" && matches!(kind(e, a), "assertion" | "thrown")
}
fn side(e: &Evidence, a: &Args, conditioned: bool) -> Value {
    let why = (e.from == Some("run")).then_some(if conditioned {
        "a side under a condition is never stored"
    } else if a.repeat > 1 {
        "a repeated side is not stored"
    } else {
        "the standalone proof reads the stores only"
    });
    let failures = e.failures.iter().map(|f| {
        let lines = list(&f["errors"]).iter().map(|e| {
            format!("{}: {}", text(&e["name"]), text(&e["message"]))
        }).collect::<Vec<_>>().join("\n");
        object! {"test" => f["test"].clone(), "kind" => failure(f,a), "text" => lines, "errors" => f["errors"].clone()}
    }).collect::<Vec<_>>();
    object! {
        "end" => e.end, "reason" => e.why.as_deref(), "from" => e.from,
        "stored" => e.from == Some("store"), "notStored" => why, "runs" => e.runs, "failures" => failures
    }
}
fn other(k: &str) -> &'static str {
    match k {
        "import" => "the file failed to load (an import, a syntax error or a top-level throw)",
        "setup" => "the project's setup failed",
        "hook" => "a hook or the file's teardown failed",
        "timeout" => "a test or hook timed out",
        "unstaged" => {
            "the red side's failure does not record where in its test it happened (stored before Squeal recorded it, or a runner that does not); run the proof again to refresh it"
        }
        _ => "a test threw an engine error, or an error outside its body",
    }
}
fn verdict(red: &Evidence, green: Option<&Evidence>, a: &Args) -> (usize, Option<String>) {
    let kind = kind(red, a);
    match red.end {
        "pass" => return (1, None),
        "unknown" => {
            return (
                4,
                if red.why.as_deref() == Some("not run (budget)") {
                    Some("budget".into())
                } else {
                    red.why.clone()
                },
            );
        }
        "timeout" => return (2, Some("the budget stopped the red side".into())),
        "prepare" => return (2, Some("the red side's prepare failed".into())),
        _ if !counts(red, a) => {
            return (
                if kind == "unstaged" { 4 } else { 2 },
                Some(other(kind).into()),
            );
        }
        _ => (),
    }
    let Some(green) = green else {
        return (4, Some("green side: not run".into()));
    };
    match green.end {
        "pass" => {
            let reason = red
                .failures
                .iter()
                .flat_map(|f| list(&f["errors"]))
                .find(|e| classify(e, &a.red_errors) == "thrown")
                .map(|e| {
                    let line = format!(
                        "{}: {}",
                        text(&e["name"]),
                        text(&e["message"])
                            .lines()
                            .next()
                            .unwrap_or_default()
                            .trim()
                    );
                    format!(
                        "red on a thrown error, not an assertion: {}",
                        line.chars().take(200).collect::<String>()
                    )
                });
            (0, reason)
        }
        "unknown" => {
            let reason = green.why.as_deref().unwrap_or("not run");
            (
                4,
                Some(if reason == "not run (budget)" {
                    "budget".into()
                } else {
                    format!("green side: {reason}")
                }),
            )
        }
        "timeout" => (3, Some("the green side timed out".into())),
        "prepare" => (3, Some("the green side not prepared".into())),
        _ => (3, Some("the green side failed".into())),
    }
}
pub fn file(
    f: &TestFileRef,
    a: &Args,
    red: &Evidence,
    green: Option<&Evidence>,
    control: Option<&Evidence>,
    imports: Value,
) -> (usize, Value) {
    let (index, mut reason) = verdict(red, green, a);
    let evidence = counts(red, a).then(|| kind(red, a));
    let why = match red.end {
        "pass" => "red passed: nothing to prove",
        "unknown" if red.why.as_deref() == Some("not run (budget)") => {
            "red not run (budget): nothing to compare"
        }
        "unknown" => "red has no result: nothing to compare",
        _ => "red failed for another reason: nothing to prove",
    };
    let reading = control.map(|c| {
        if c.end == "pass" {
            "red only under the conditions"
        } else if counts(c, a) {
            "red without them too"
        } else {
            "not known"
        }
    });
    if index == 0 && reading == Some("red without them too") {
        let note = "red without the conditions too: the conditions are not shown to matter";
        reason = Some(reason.map_or(note.into(), |s| format!("{s}; {note}")));
    }
    (
        index,
        object! {"project"=>&f.project,"path"=>&f.path,"verdict"=>VERDICTS[index],"reason"=>reason,"evidence"=>evidence,
        "red"=>side(red,a,a.conditioned()),"green"=>green.map(|g|side(g,a,a.conditioned())),"greenNotRun"=>green.is_none().then_some(why),
        "control"=>control.map(|c|side(c,a,false)),"controlReading"=>reading,"controlNotRun"=>(a.conditioned()&&control.is_none()).then_some(why),"changedImports"=>imports},
    )
}
