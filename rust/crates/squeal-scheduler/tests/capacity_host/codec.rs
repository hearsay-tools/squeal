//! The TS mark file body, read (`parseMark`) and written (`writeMarkAt`),
//! for the simulated directory. The product's codec is 032-360's.

use squeal_json::{Value, object, to_string};
use squeal_scheduler::capacity::host::{Mark, Project};

pub fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Int(i) => Some(*i as f64),
        Value::Real(r) => Some(*r),
        _ => None,
    }
}
/// TS `isCount`: a non-negative integer, `2.0` included.
pub fn count(v: &Value) -> Option<usize> {
    let n = num(v)?;
    (n.fract() == 0.0 && n >= 0.0).then_some(n as usize)
}

/// TS `parseMark`: a malformed mark is skipped, missing fields stay absent.
pub fn parse_mark(text: &str) -> Option<Mark> {
    let raw = squeal_json::parse(text).ok()?;
    raw.as_object()?;
    let since = match raw.get("since")? {
        Value::Null => None,
        v => Some(num(v)? as i64),
    };
    let p = &raw["project"];
    let project = match (p["id"].as_str(), count(&p["slots"])) {
        (Some(id), Some(slots)) => Some(Project {
            id: id.to_owned(),
            slots,
        }),
        _ => None,
    };
    Some(Mark {
        id: raw["id"].as_str()?.to_owned(),
        want: count(&raw["want"])?,
        grant: count(&raw["grant"])?,
        since,
        slow: raw["slow"].as_bool() == Some(true),
        least: count(&raw["least"]).filter(|l| *l > 1).unwrap_or(1),
        project,
        cores: num(&raw["cores"]).filter(|c| c.is_finite() && *c >= 0.0),
        background: count(&raw["background"]),
    })
}

/// TS `writeMarkAt`'s body, without the exec fields.
pub fn write_mark(m: &Mark) -> String {
    let mut body = object! {
        "v" => 1, "id" => &m.id, "want" => m.want as i64, "grant" => m.grant as i64,
        "since" => m.since,
        "project" => m.project.as_ref().map(|p| object!{"id" => &p.id, "slots" => p.slots as i64}),
    };
    let Value::Object(o) = &mut body else {
        unreachable!()
    };
    if m.slow {
        o.insert("slow", true);
    }
    if m.least > 1 {
        o.insert("least", m.least as i64);
    }
    if let Some(c) = m.cores {
        o.insert("cores", (c * 100.0).round() / 100.0);
    }
    if let Some(b) = m.background {
        o.insert("background", b as i64);
    }
    to_string(&body)
}
