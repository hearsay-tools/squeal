use super::*;
pub(super) fn decode(r: &Row<'_>) -> Result<State> {
    let check = match r.get::<_, String>(1)?.as_str() {
        "test" => Check::Test(r.get::<_, String>(2)?.into()),
        "file" => Check::File,
        _ => return Err(Error::InvalidQuery),
    };
    let outcome = outcome(&r.get::<_, String>(3)?)?;
    let location = match r.get::<_, Option<String>>(5)? {
        Some(path) => Some(SourceLocation {
            path: path.into(),
            line: r.get(6)?,
            column: r.get(7)?,
        }),
        None => None,
    };
    let js = |i| r.get::<_, Option<String>>(i).map(|v| v.map(JsString::from));
    Ok(State {
        check,
        outcome,
        duration_ms: r.get(4)?,
        location,
        summary: js(8)?,
        fingerprint: js(9)?,
    })
}

/// `write::outcome`, read back.
pub(in crate::results) fn outcome(text: &str) -> Result<Outcome> {
    Ok(match text {
        "pass" => Outcome::Pass,
        "fail" => Outcome::Fail,
        "skip" => Outcome::Skip,
        "unknown" => Outcome::Unknown,
        _ => return Err(Error::InvalidQuery),
    })
}

pub(super) fn ordered(record: &Value, mut rows: HashMap<i64, State>) -> Option<Vec<State>> {
    let order = record["order"].as_array()?;
    if order.is_empty() || order.len() != rows.len() {
        return None;
    }
    order
        .iter()
        .map(|item| {
            let mut s = rows.remove(&item.as_i64().or_else(|| item[0].as_i64())?)?;
            if let Some(n) = item[1].as_js_str() {
                s.check = Check::Test(n.clone());
            }
            if let Some(path) = item[2].as_js_str() {
                s.location.as_mut()?.path = path.clone();
            }
            if let Some(summary) = item[3].as_js_str() {
                s.summary = Some(summary.clone());
            }
            if let Some(fp) = item[4].as_js_str() {
                s.fingerprint = Some(fp.clone());
            }
            Some(s)
        })
        .collect()
}
