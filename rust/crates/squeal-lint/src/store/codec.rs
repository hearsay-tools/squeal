use crate::core::*;
use rusqlite::{Error, Result, Row, types::Type};
use squeal_json::{Value, object, parse, to_string};

fn invalid(field: &str) -> Error {
    Error::FromSqlConversionFailure(0, Type::Text, format!("invalid lint.sqlite {field}").into())
}
pub(super) fn field<T>(r: &Row<'_>, name: &str, parse: fn(&str) -> Option<T>) -> Result<T> {
    parse(&r.get::<_, String>(name)?).ok_or_else(|| invalid(name))
}
pub(super) fn check(r: &Row<'_>) -> Result<LintCheckId> {
    Ok(LintCheckId {
        path: r.get("path")?,
        tool: field(r, "tool", LintTool::parse)?,
    })
}
impl From<&LintFinding> for Value {
    fn from(f: &LintFinding) -> Self {
        object! {
            "rule" => f.rule.as_ref(),
            "message" => &f.message,
            "severity" => f.severity.as_str(),
            "line" => i64::from(f.line),
            "column" => i64::from(f.column),
            "lineHash" => &f.line_hash
        }
    }
}
impl LintFinding {
    pub fn from_json(v: &Value) -> Option<Self> {
        Some(Self {
            rule: match &v["rule"] {
                Value::Null => None,
                s => Some(s.as_js_str()?.clone()),
            },
            message: v["message"].as_js_str()?.clone(),
            severity: LintSeverity::parse(v["severity"].as_str()?)?,
            line: v["line"].as_i64()?.try_into().ok()?,
            column: v["column"].as_i64()?.try_into().ok()?,
            line_hash: v["lineHash"].as_str()?.into(),
        })
    }
}
pub(super) fn encode(findings: &[LintFinding]) -> String {
    to_string(&Value::Array(findings.iter().map(Value::from).collect()))
}
pub(super) fn decode(r: &Row<'_>, name: &str) -> Result<Vec<LintFinding>> {
    let raw: String = r.get(name)?;
    parse(&raw)
        .ok()
        .and_then(|v| v.as_array()?.iter().map(LintFinding::from_json).collect())
        .ok_or_else(|| invalid(name))
}
