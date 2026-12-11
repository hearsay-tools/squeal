//! `storedNotRun` (`src/core/not-run.ts`): the not-run reason a stored record holds, as a reader
//! of this release uses it, built in the parsers' property order.

use std::sync::LazyLock;

use fancy_regex::Regex;
use squeal_json::{JsString, Object, Value, object};

/// `storedNotRun(stored, sentence)`. `stored` is `None` where the record has no such member
/// (`undefined`); an explicit `null` is no reason. Otherwise the value when this reader knows its
/// kind and members, else what a sentence of a release before 0.1.684 says.
pub fn stored_not_run(stored: Option<&Value>, sentence: &JsString) -> Option<Value> {
    if matches!(stored, Some(Value::Null)) {
        return None;
    }
    stored.and_then(parse_reason).or_else(|| legacy(sentence))
}

fn record(value: &Value) -> Option<&Object> {
    value.as_object()
}

/// `parseNotRunReason`.
fn parse_reason(value: &Value) -> Option<Value> {
    let kind = record(value)?.get("kind")?.as_js_str()?;
    if kind.as_str() == Some("several") {
        let reasons = value.get("reasons")?.as_array()?;
        let each: Vec<Value> = reasons.iter().filter_map(parse_one).collect();
        // `mergedNotRun`: none, the one, or `several` in the parts' order.
        return match each.len() {
            0 => None,
            1 => each.into_iter().next(),
            _ => Some(object! { "kind" => "several", "reasons" => Value::Array(each) }),
        };
    }
    parse_one(value)
}

/// `parseOne`: a reason of one kind this reader knows, rebuilt member by member.
fn parse_one(value: &Value) -> Option<Value> {
    let v = record(value)?;
    let text = |key: &str| v.get(key).and_then(Value::as_js_str).cloned();
    let kind = v.get("kind")?.as_str()?;
    Some(match kind {
        "remote-unreachable" => object! { "kind" => kind, "remote" => text("remote")? },
        "remote-lost" => {
            let files = v
                .get("files")
                .filter(|f| matches!(f, Value::Int(_) | Value::Real(_)))?;
            let when_lost = v.get("whenLost").and_then(Value::as_str)?;
            if when_lost != "not-run" && when_lost != "local" {
                return None;
            }
            object! {
                "kind" => kind,
                "remote" => text("remote")?,
                "files" => files.clone(),
                "why" => text("why")?,
                "whenLost" => when_lost,
            }
        }
        "remote-refused" => {
            object! { "kind" => kind, "remote" => text("remote")?, "why" => text("why")? }
        }
        "pool-full" => pool_full(v)?,
        "unbound" => {
            let summary = text("summary")?;
            let waits = v.get("waitsForLease").and_then(Value::as_bool)?;
            let call = v.get("call").and_then(Value::as_str)?;
            if call != "run" && call != "plan" {
                return None;
            }
            object! { "kind" => kind, "summary" => summary, "waitsForLease" => waits, "call" => call }
        }
        "not-planned" => not_planned(v)?,
        "lane-closed" => object! { "kind" => kind, "remote" => text("remote")? },
        "container" => object! { "kind" => kind, "note" => text("note")? },
        "cancelled" => object! { "kind" => kind },
        _ => return None,
    })
}

fn pool_full(v: &Object) -> Option<Value> {
    let remote = v.get("remote")?.as_js_str()?;
    let pool = v.get("pool")?.as_js_str()?;
    let counts = match v.get("counts") {
        None => None,
        Some(Value::String(counts)) => Some(counts),
        Some(_) => return None,
    };
    let when_full = v.get("whenFull").and_then(Value::as_str)?;
    if !matches!(when_full, "wait" | "local" | "not-run") {
        return None;
    }
    let mut out = Object::new();
    out.insert("kind", "pool-full");
    out.insert("remote", remote);
    out.insert("pool", pool);
    if let Some(counts) = counts {
        out.insert("counts", counts);
    }
    out.insert("whenFull", when_full);
    Some(Value::Object(out))
}

fn not_planned(v: &Object) -> Option<Value> {
    let remote = v.get("remote")?.as_js_str()?;
    let why = v.get("why")?.as_js_str()?;
    let state = v.get("state").and_then(Value::as_str)?;
    match state {
        "not connected" | "refused" => Some(object! {
            "kind" => "not-planned", "remote" => remote, "state" => state, "why" => why,
        }),
        "unreachable" => {
            let since = v.get("since")?.as_js_str()?;
            Some(object! {
                "kind" => "not-planned",
                "remote" => remote,
                "state" => "unreachable",
                "why" => why,
                "since" => since,
            })
        }
        _ => None,
    }
}

/// JavaScript's `\s` and `.`, `\S` and `\d` spelled out, so the patterns read as V8 reads them.
macro_rules! js_pattern {
    ($pattern:literal) => {
        LazyLock::new(|| {
            let ws = r"\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";
            let pattern = $pattern
                .replace(r"\S", &format!("[^{ws}]"))
                .replace(r"\d", "[0-9]")
                .replace('.', r"[^\n\r\u{2028}\u{2029}]");
            Regex::new(&pattern).expect("a valid pattern")
        })
    };
}

static LEGACY_RUN: LazyLock<Regex> = js_pattern!(
    r"remote (\S+) (?:refused \((.*)\)|unreachable(?: during the run of (\d+) files \((.*)\))?); not run here"
);
static LEGACY_PLAN: LazyLock<Regex> = js_pattern!(
    r"remote (\S+) (?:(refused): (.*)|(unreachable) since (\S+) \((.*)\)|(not connected) \((.*)\)); not planned here"
);

/// `legacyNotRun`: the outage a sentence of a release before 0.1.684 names under
/// `whenLost: "not-run"`, and nothing for any other sentence.
///
/// The patterns run over the lossy text, where each lone surrogate is one U+FFFD: both are one
/// UTF-16 code unit, and every class here that matches one matches the other, so a match's
/// code-unit offsets are the sentence's own. Each group is cut from the sentence at those
/// offsets, so a lone surrogate it holds is kept.
fn legacy(sentence: &JsString) -> Option<Value> {
    let lossy = sentence.to_string_lossy();
    let lossy: &str = &lossy;
    if !lossy.contains("whenLost \"not-run\"") {
        return None;
    }
    let units = |byte: usize| lossy[..byte].encode_utf16().count();
    let group = |c: &fancy_regex::Captures<'_, str>, i: usize| {
        c.get(i)
            .map(|m| Value::from(sentence.slice(units(m.start()), units(m.end()))))
    };
    let or_empty_of = |c: &fancy_regex::Captures<'_, str>, i: usize| {
        group(c, i).unwrap_or_else(|| Value::from(""))
    };
    if let Ok(Some(run)) = LEGACY_RUN.captures(lossy) {
        let remote = group(&run, 1)?;
        if let Some(refusal) = group(&run, 2) {
            return Some(
                object! { "kind" => "remote-refused", "remote" => remote, "why" => refusal },
            );
        }
        let Some(lost) = group(&run, 4) else {
            return Some(object! { "kind" => "remote-unreachable", "remote" => remote });
        };
        // Digits only: the same text either way.
        let files = run.get(3).map_or("", |m| m.as_str());
        return Some(object! {
            "kind" => "remote-lost",
            "remote" => remote,
            "files" => js_number(files),
            "why" => lost,
            "whenLost" => "not-run",
        });
    }
    let plan = LEGACY_PLAN.captures(lossy).ok()??;
    let remote = group(&plan, 1)?;
    let or_empty = |i: usize| or_empty_of(&plan, i);
    if group(&plan, 2).is_some() {
        return Some(object! {
            "kind" => "not-planned", "remote" => remote, "state" => "refused", "why" => or_empty(3),
        });
    }
    if group(&plan, 4).is_some() {
        return Some(object! {
            "kind" => "not-planned",
            "remote" => remote,
            "state" => "unreachable",
            "why" => or_empty(6),
            "since" => or_empty(5),
        });
    }
    if group(&plan, 7).is_some() {
        return Some(object! {
            "kind" => "not-planned", "remote" => remote, "state" => "not connected", "why" => or_empty(8),
        });
    }
    None
}

/// `Number(digits)` for ASCII digits: a safe integer, else the nearest double.
fn js_number(digits: &str) -> Value {
    match digits.parse::<i64>() {
        Ok(n) => Value::from(n),
        Err(_) => Value::Real(digits.parse::<f64>().unwrap_or(f64::NAN)),
    }
}
