//! A consumer's registration, the `revision-registered:<worktree>` meta row
//! (`src/core/delivery/registered.ts`, `slots.ts`): one JSON object per worktree from a
//! consumer's slot, `"<session>\n<agent>"`, to its registration.

use squeal_json::{JsString, Object, Value};

use super::Consumer;
use crate::{Snapshot, StoreError};

/// Where a consumer's changes start: after `since`, with the revision ranges `(after, upTo]` it
/// was away left out. Revisions are JavaScript numbers here, as the row holds them.
#[derive(Debug, Clone, PartialEq)]
pub struct Registration {
    pub since: f64,
    pub gaps: Vec<(f64, f64)>,
    /// The `startedAt` of the daemon past its start scan when the consumer registered.
    pub scanned: Option<f64>,
    /// The commit `HEAD` named at the first registration (row 011-312).
    pub head: Option<JsString>,
}

/// `registeredMetaKey`: the meta key of a worktree's registrations.
pub fn registered_meta_key(worktree_id: &str) -> String {
    format!("revision-registered:{worktree_id}")
}

/// A consumer's name in a per-consumer meta row.
pub fn slot(consumer: &Consumer) -> String {
    format!("{}\n{}", consumer.session_id, consumer.agent_id)
}

/// `consumer`'s registration; `None` when none is recorded, or its value does not read as one.
pub fn registration(
    s: &Snapshot<'_>,
    consumer: &Consumer,
) -> Result<Option<Registration>, StoreError> {
    let all = read_all(s, &registered_meta_key(&consumer.worktree_id))?;
    Ok(all.get(&slot(consumer)).and_then(to_registration))
}

/// `readAll`: the row's object; empty when it is missing, not JSON or no object.
fn read_all(s: &Snapshot<'_>, key: &str) -> Result<Object, StoreError> {
    Ok(match s.meta(key)?.map(|text| squeal_json::parse(&text)) {
        Some(Ok(Value::Object(object))) => object,
        _ => Object::new(),
    })
}

/// `typeof value === "number"`.
fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

/// `toRegistration`: a bare number, or `{ since, gaps, scanned?, head? }`.
fn to_registration(value: &Value) -> Option<Registration> {
    if let Some(since) = number(value) {
        return Some(Registration {
            since,
            gaps: Vec::new(),
            scanned: None,
            head: None,
        });
    }
    let object = value.as_object()?;
    let since = object.get("since").and_then(number)?;
    let gaps = object
        .get("gaps")?
        .as_array()?
        .iter()
        .map(|gap| match gap.as_array()?.as_slice() {
            [after, up_to] => Some((number(after)?, number(up_to)?)),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Registration {
        since,
        gaps,
        scanned: object.get("scanned").and_then(number),
        head: object.get("head").and_then(Value::as_js_str).cloned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str) -> Option<Registration> {
        to_registration(&squeal_json::parse(text).unwrap())
    }

    #[test]
    fn reads_the_bare_number_and_the_object_forms() {
        assert_eq!(of("3").unwrap().since, 3.0);
        let r = of(r#"{"since":2,"gaps":[[3,5]],"scanned":1000,"head":"abc"}"#).unwrap();
        assert_eq!(
            (r.since, r.gaps, r.scanned),
            (2.0, vec![(3.0, 5.0)], Some(1000.0))
        );
        assert_eq!(r.head.unwrap(), "abc");
    }

    #[test]
    fn refuses_what_typescript_refuses() {
        for text in [
            r#""3""#,
            "null",
            r#"{"since":2}"#,
            r#"{"since":"2","gaps":[]}"#,
            r#"{"since":2,"gaps":[[1]]}"#,
            r#"{"since":2,"gaps":[[1,"2"]]}"#,
            "[2]",
        ] {
            assert_eq!(of(text), None, "{text}");
        }
        // Wrong-typed optional fields are left out, the registration stays.
        let r = of(r#"{"since":2,"gaps":[],"scanned":"x","head":4}"#).unwrap();
        assert_eq!((r.scanned, r.head), (None, None));
    }
}
