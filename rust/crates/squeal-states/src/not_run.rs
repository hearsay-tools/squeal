//! A stored not-run reason as its reader may use it (`storedNotRun`, `src/core/not-run.ts`): the
//! value a record stored when this reader knows its kind and members, else what the sentence of a
//! release before 0.1.684 says.

use std::sync::LazyLock;

use fancy_regex::{Captures, Regex};
use squeal_json::{JsString, Object, Value};

use crate::js::{is_num, is_text};

/// `storedNotRun(stored, sentence)`; `stored` is `None` when the record has no such field.
pub fn stored_not_run(stored: Option<&Value>, sentence: &JsString) -> Option<Value> {
    if stored.is_some_and(Value::is_null) {
        return None;
    }
    stored
        .and_then(parse_not_run)
        .or_else(|| legacy_not_run(sentence))
}

/// `parseNotRunReason`.
fn parse_not_run(value: &Value) -> Option<Value> {
    let kind = record_kind(value)?;
    if kind != "several" {
        return parse_one(value);
    }
    let reasons = value.get("reasons")?.as_array()?;
    // `mergedNotRun(value.reasons.map(parseOne))`: one `several` flattens; under two, the one.
    let each: Vec<Value> = reasons
        .iter()
        .filter_map(parse_one)
        .flat_map(
            |r| match r.get("reasons").filter(|_| r["kind"] == "several") {
                Some(Value::Array(inner)) => inner.clone(),
                _ => vec![r],
            },
        )
        .collect();
    if each.len() < 2 {
        return each.into_iter().next();
    }
    let mut o = Object::new();
    o.insert("kind", "several");
    o.insert("reasons", Value::Array(each));
    Some(Value::Object(o))
}

/// `isRecord(value) && typeof value.kind === "string"`: the kind.
fn record_kind(value: &Value) -> Option<&str> {
    match value {
        Value::Object(o) => o.get("kind")?.as_str(),
        _ => None,
    }
}

fn reason(kind: &str, fields: &[(&str, &Value)]) -> Value {
    let mut o = Object::new();
    o.insert("kind", kind);
    for (key, value) in fields {
        o.insert(*key, (*value).clone());
    }
    Value::Object(o)
}

/// `parseOne`: a reason of a kind `PARSERS` names, its members checked.
fn parse_one(v: &Value) -> Option<Value> {
    let kind = record_kind(v)?;
    let field = |key: &str| v.get(key).unwrap_or(&Value::Null);
    let text = |key: &str| is_text(v.get(key));
    match kind {
        "remote-unreachable" if text("remote") => {
            Some(reason(kind, &[("remote", field("remote"))]))
        }
        "remote-lost" if text("remote") && is_num(v.get("files")) && text("why") => {
            let lost = field("whenLost");
            (*lost == "not-run" || *lost == "local").then(|| {
                let keys = ["remote", "files", "why", "whenLost"];
                reason(kind, &keys.map(|k| (k, field(k))))
            })
        }
        "remote-refused" if text("remote") && text("why") => Some(reason(
            kind,
            &[("remote", field("remote")), ("why", field("why"))],
        )),
        "pool-full" => parse_pool_full(v),
        "unbound" => {
            let ok = text("summary")
                && v.get("waitsForLease").and_then(Value::as_bool).is_some()
                && (*field("call") == "run" || *field("call") == "plan");
            ok.then(|| {
                let keys = ["summary", "waitsForLease", "call"];
                reason(kind, &keys.map(|k| (k, field(k))))
            })
        }
        "not-planned" if text("remote") && text("why") => {
            let state = field("state");
            let mut keys = vec!["remote", "state", "why"];
            if *state == "unreachable" && text("since") {
                keys.push("since");
            } else if *state != "not connected" && *state != "refused" {
                return None;
            }
            let fields: Vec<(&str, &Value)> = keys.into_iter().map(|k| (k, field(k))).collect();
            Some(reason(kind, &fields))
        }
        "lane-closed" if text("remote") => Some(reason(kind, &[("remote", field("remote"))])),
        "container" if text("note") => Some(reason(kind, &[("note", field("note"))])),
        "cancelled" => Some(reason(kind, &[])),
        _ => None,
    }
}

fn parse_pool_full(v: &Value) -> Option<Value> {
    if !is_text(v.get("remote")) || !is_text(v.get("pool")) {
        return None;
    }
    let counts = v.get("counts");
    if counts.is_some_and(|c| c.as_js_str().is_none()) {
        return None;
    }
    let full = v.get("whenFull")?;
    if *full != "wait" && *full != "local" && *full != "not-run" {
        return None;
    }
    let mut o = Object::new();
    o.insert("kind", "pool-full");
    o.insert("remote", v["remote"].clone());
    o.insert("pool", v["pool"].clone());
    if let Some(counts) = counts {
        o.insert("counts", counts.clone());
    }
    o.insert("whenFull", full.clone());
    Some(Value::Object(o))
}

/// JavaScript's `\S`, `.` and `\d` in the legacy patterns.
const NOT_SPACE: &str = r"[^\t\n\x0B\x0C\r \xA0\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]";
const ANY: &str = r"[^\n\r\x{2028}\x{2029}]";

fn js_pattern(source: &str) -> Regex {
    let text = source
        .replace(r"\S", NOT_SPACE)
        .replace(r"\d", "[0-9]")
        .replace(".*", &format!("{ANY}*"));
    Regex::new(&text).expect("a legacy not-run pattern")
}

/// `LEGACY_RUN`.
static LEGACY_RUN: LazyLock<Regex> = LazyLock::new(|| {
    js_pattern(
        r"remote (\S+) (?:refused \((.*)\)|unreachable(?: during the run of (\d+) files \((.*)\))?); not run here",
    )
});

/// `LEGACY_PLAN`.
static LEGACY_PLAN: LazyLock<Regex> = LazyLock::new(|| {
    js_pattern(
        r"remote (\S+) (?:(refused): (.*)|(unreachable) since (\S+) \((.*)\)|(not connected) \((.*)\)); not planned here",
    )
});

/// A JavaScript string as the legacy patterns read it: each lone surrogate as U+FFFD, which every
/// class of theirs treats as it treats a lone surrogate (`\S` and `.` take it, nothing else
/// names it), and where each character of the text starts in the string's UTF-16 code units.
struct Matched {
    text: String,
    /// `(byte offset in text, code unit offset in the string)` of each character, then the end.
    starts: Vec<(usize, usize)>,
    source: JsString,
}

impl Matched {
    fn new(source: &JsString) -> Self {
        let mut text = String::new();
        let mut starts = Vec::new();
        let mut unit = 0;
        for point in source.code_points() {
            starts.push((text.len(), unit));
            let c = point.unwrap_or('\u{FFFD}');
            text.push(c);
            unit += point.map_or(1, char::len_utf16);
        }
        starts.push((text.len(), unit));
        Self {
            text,
            starts,
            source: source.clone(),
        }
    }

    fn unit_at(&self, byte: usize) -> usize {
        let at = self
            .starts
            .binary_search_by_key(&byte, |(b, _)| *b)
            .expect("a match starts and ends at a character");
        self.starts[at].1
    }

    /// Capture `i` as the original string's code units.
    fn capture(&self, c: &Captures<'_, str>, i: usize) -> Option<Value> {
        let m = c.get(i)?;
        let text = self
            .source
            .slice(self.unit_at(m.start()), self.unit_at(m.end()));
        Some(Value::String(text))
    }
}

/// `legacyNotRun(sentence)`.
fn legacy_not_run(sentence: &JsString) -> Option<Value> {
    let matched = Matched::new(sentence);
    let sentence = matched.text.as_str();
    if !sentence.contains("whenLost \"not-run\"") {
        return None;
    }
    let text = |c: &Captures<'_, str>, i: usize| matched.capture(c, i);
    if let Ok(Some(run)) = LEGACY_RUN.captures(sentence) {
        let remote = text(&run, 1)?;
        if let Some(refusal) = text(&run, 2) {
            return Some(reason(
                "remote-refused",
                &[("remote", &remote), ("why", &refusal)],
            ));
        }
        let Some(lost) = text(&run, 4) else {
            return Some(reason("remote-unreachable", &[("remote", &remote)]));
        };
        let files = js_digits(run.get(3).map_or("", |m| m.as_str()));
        let when = Value::from("not-run");
        let fields = [
            ("remote", &remote),
            ("files", &files),
            ("why", &lost),
            ("whenLost", &when),
        ];
        return Some(reason("remote-lost", &fields));
    }
    let plan = LEGACY_PLAN.captures(sentence).ok()??;
    let remote = text(&plan, 1)?;
    let or_empty = |i: usize| text(&plan, i).unwrap_or_else(|| Value::from(""));
    let state = |s: &str| Value::from(s);
    if plan.get(2).is_some() {
        let fields = [
            ("remote", &remote),
            ("state", &state("refused")),
            ("why", &or_empty(3)),
        ];
        return Some(reason("not-planned", &fields));
    }
    if plan.get(4).is_some() {
        let fields = [
            ("remote", &remote),
            ("state", &state("unreachable")),
            ("why", &or_empty(6)),
            ("since", &or_empty(5)),
        ];
        return Some(reason("not-planned", &fields));
    }
    if plan.get(7).is_some() {
        let fields = [
            ("remote", &remote),
            ("state", &state("not connected")),
            ("why", &or_empty(8)),
        ];
        return Some(reason("not-planned", &fields));
    }
    None
}

/// `Number(digits)` of ASCII digits.
fn js_digits(digits: &str) -> Value {
    match digits.parse::<i64>() {
        Ok(n) => Value::from(n),
        Err(_) => Value::Real(digits.parse::<f64>().unwrap_or(f64::NAN)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn js(text: &str) -> JsString {
        JsString::from(text)
    }

    fn json(v: Option<Value>) -> String {
        v.map_or("undefined".to_owned(), |v| squeal_json::to_string(&v))
    }

    #[test]
    fn reads_legacy_sentences_as_the_patterns_do() {
        assert_eq!(
            json(legacy_not_run(&js(
                "remote box unreachable during the run of 12 files (socket closed); not run here (whenLost \"not-run\")"
            ))),
            r#"{"kind":"remote-lost","remote":"box","files":12,"why":"socket closed","whenLost":"not-run"}"#
        );
        assert_eq!(
            json(legacy_not_run(&js(
                "remote box unreachable; not run here (whenLost \"not-run\")"
            ))),
            r#"{"kind":"remote-unreachable","remote":"box"}"#
        );
        assert_eq!(
            json(legacy_not_run(&js(
                "remote box unreachable since 12:00 (timeout); not planned here (whenLost \"not-run\")"
            ))),
            r#"{"kind":"not-planned","remote":"box","state":"unreachable","why":"timeout","since":"12:00"}"#
        );
        assert_eq!(
            json(legacy_not_run(&js("remote box refused (x); not run here"))),
            "undefined"
        );
    }

    #[test]
    fn keeps_a_lone_surrogate_in_what_a_legacy_sentence_captures() {
        let mut sentence = js("remote b");
        sentence.push_js(&JsString::from_utf16(vec![0xD800]));
        sentence.push_str(
            "x unreachable during the run of 3 files (cut \u{1F600}); not run here (whenLost \"not-run\")",
        );
        assert_eq!(
            json(legacy_not_run(&sentence)),
            r#"{"kind":"remote-lost","remote":"b\ud800x","files":3,"why":"cut 😀","whenLost":"not-run"}"#
        );
    }

    #[test]
    fn keeps_known_kinds_in_their_parsers_order() {
        let stored = squeal_json::parse(
            r#"{"whenFull":"wait","pool":"p","kind":"pool-full","remote":"r","extra":1}"#,
        )
        .unwrap();
        assert_eq!(
            json(stored_not_run(Some(&stored), &js(""))),
            r#"{"kind":"pool-full","remote":"r","pool":"p","whenFull":"wait"}"#
        );
        assert_eq!(
            json(stored_not_run(Some(&Value::Null), &js(""))),
            "undefined"
        );
    }
}
