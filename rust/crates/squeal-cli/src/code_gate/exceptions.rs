use super::{number, set, text};
use squeal_json::{Value, object, parse};
use std::path::Path;

pub fn load(path: &Path) -> Result<Vec<Value>, String> {
    let json = std::fs::read_to_string(path).map_err(|e| format!("cannot be read: {e}"))?;
    let v = parse(&json).map_err(|e| format!("not JSON: {e}"))?;
    if v.as_object().is_none() {
        return Err("not a JSON object".into());
    }
    if v["format"] != "squeal-code-exceptions/1" {
        return Err(format!(
            "format is {}, not \"squeal-code-exceptions/1\"",
            v.get("format")
                .map_or("undefined".into(), squeal_json::to_string)
        ));
    }
    let mut entries = vec![];
    for (i, e) in v["entries"]
        .as_array()
        .ok_or("entries is not a list")?
        .iter()
        .enumerate()
    {
        entries.push(entry(e).map_err(|msg| format!("entry {}: {msg}", i + 1))?);
    }
    entries.sort_by(|x, y| {
        ["path", "qualifiedName", "measure", "kind", "bodyHash"]
            .into_iter()
            .map(|k| text(&x[k]).cmp(text(&y[k])))
            .find(|o| !o.is_eq())
            .unwrap_or_else(|| number(&x["value"]).total_cmp(&number(&y["value"])))
    });
    Ok(entries)
}
fn entry(e: &Value) -> Result<Value, String> {
    if e.as_object().is_none() {
        return Err("not a JSON object".into());
    }
    for k in [
        "path",
        "qualifiedName",
        "bodyHash",
        "issue",
        "approver",
        "baseCommit",
    ] {
        if text(&e[k]).is_empty() {
            return Err(format!("{k} is not a non-empty string"));
        }
    }
    if !matches!(text(&e["measure"]), "complexity" | "crap") {
        return Err("measure is not complexity or crap".into());
    }
    if !matches!(text(&e["kind"]), "inherited" | "approved") {
        return Err("kind is not inherited or approved".into());
    }
    if !number(&e["value"]).is_finite() || number(&e["value"]) < 0. {
        return Err("value is not a number at or above 0".into());
    }
    if !text(&e["issue"])
        .split_once(':')
        .is_some_and(|(scheme, rest)| {
            !scheme.is_empty()
                && !rest.trim_start_matches('/').is_empty()
                && scheme
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b))
        })
    {
        return Err("issue is not a URL".into());
    }
    Ok([
        "path",
        "qualifiedName",
        "bodyHash",
        "measure",
        "kind",
        "value",
        "issue",
        "approver",
        "baseCommit",
    ]
    .into_iter()
    .map(|k| (k, e[k].clone()))
    .collect::<squeal_json::Object>()
    .into())
}
fn matches(e: &Value, row: &Value) -> bool {
    e["path"] == row["path"] && e["qualifiedName"] == row["qualifiedName"]
}
pub fn unused(entries: &[Value], base: &str, rows: &[Value]) -> Vec<Value> {
    entries
        .iter()
        .filter_map(|e| {
            let why = if e["baseCommit"] != base {
                "base-commit"
            } else if !rows.iter().any(|r| matches(e, r)) {
                "no-function"
            } else if rows
                .iter()
                .any(|r| matches(e, r) && e["bodyHash"] == r["bodyHash"])
            {
                return None;
            } else {
                "body-hash"
            };
            Some(object! {"entry"=>e.clone(),"why"=>why})
        })
        .collect()
}
pub struct Judgement<'a> {
    pub limit: f64,
    pub base: &'a str,
    pub before: Option<i64>,
    pub evidence: &'static str,
    pub gap: Option<&'static str>,
}
impl Judgement<'_> {
    pub fn apply(&self, row: &mut Value, entries: &[Value]) {
        let cc = number(&row["complexity"]);
        let over = cc > self.limit;
        let mut uses = vec![];
        for e in entries.iter().filter(|e| {
            e["baseCommit"] == self.base && matches(e, row) && e["bodyHash"] == row["bodyHash"]
        }) {
            let complexity = e["measure"] == "complexity";
            let value = number(&e["value"]);
            let outcome = if !complexity && self.evidence == "incomplete" {
                "incomplete"
            } else if if complexity {
                !over
            } else {
                self.evidence != "violation"
            } {
                "not-needed"
            } else if e["kind"] == "inherited" {
                match self.before.map(|v| v as f64) {
                    None => "not-at-base",
                    Some(old) if complexity && old <= self.limit => "not-over-at-base",
                    Some(old) if cc > old => "worse-than-base",
                    Some(old)
                        if (if complexity {
                            old
                        } else {
                            number(&row["crap"])
                        }) > value =>
                    {
                        "over-value"
                    }
                    _ => "covers",
                }
            } else if number(&row[text(&e["measure"])]) > value {
                "over-value"
            } else {
                "covers"
            };
            uses.push(
                object! {"entry"=>e.clone(),"outcome"=>outcome,"baseComplexity"=>self.before},
            );
        }
        if uses.is_empty() {
            return;
        }
        let covers = |k: &str| {
            uses.iter()
                .any(|u| u["outcome"] == "covers" && u["entry"]["measure"] == k)
        };
        if (!over || covers("complexity"))
            && (self.evidence != "violation" || covers("crap"))
            && uses.iter().any(|u| u["outcome"] == "covers")
        {
            if let Some(gap) = self.gap {
                set(row, "state", "incomplete");
                set(row, "gap", gap)
            } else {
                set(row, "state", "accepted")
            }
        }
        if row["state"] == "incomplete" {
            for u in &mut uses {
                if u["outcome"] == "covers" {
                    set(u, "outcome", "incomplete")
                }
            }
        }
        set(row, "exceptions", uses);
    }
}
