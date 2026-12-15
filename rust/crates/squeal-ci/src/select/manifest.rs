//! D39. Reading a manifest does not require understanding every future reason code.
use super::FORMAT;
use squeal_json::{Value, parse, to_string};

/// Decode a complete plan suitable for `ci record --select` (not a single-shard view).
pub fn read_manifest(text: &str) -> Result<Value, String> {
    let plan = parse(text).map_err(|error| {
        let why = squeal_policy::json_parse_error(&text.encode_utf16().collect::<Vec<_>>())
            .map_or_else(|| error.to_string(), |s| s.to_string());
        format!("the manifest is not JSON ({why})")
    })?;
    if plan.as_object().is_none() {
        return Err("the manifest is not a JSON object".into());
    }
    if plan["format"] != FORMAT {
        let format = plan
            .get("format")
            .map_or_else(|| "undefined".into(), to_string);
        return Err(format!("the manifest's format is {format}, not {FORMAT}"));
    }
    if !(nullable(&plan["to"], "commit", string)
        && list(&plan["exports"], export)
        && plan["full"].as_bool().is_some()
        && list(&plan["reasons"], string)
        && list(&plan["projects"], project)
        && list(&plan["shards"], shard))
    {
        return Err(format!("the manifest is not a {FORMAT} plan"));
    }
    let shards = super::items(&plan["shards"]);
    for (i, s) in shards.iter().enumerate() {
        if count(&s["count"]) != Some(shards.len() as i64)
            || count(&s["index"]) != Some((i + 1) as i64)
        {
            return Err(format!(
                "the manifest's shards do not read: shard {} of {} names itself {}/{}",
                i + 1,
                shards.len(),
                to_string(&s["index"]),
                to_string(&s["count"])
            ));
        }
    }
    Ok(plan)
}

fn string(v: &Value) -> bool {
    v.as_js_str().is_some()
}
fn count(v: &Value) -> Option<i64> {
    match v {
        Value::Int(n) if *n >= 0 => Some(*n),
        Value::Real(n)
            if (0.0..=squeal_json::MAX_SAFE_INTEGER as f64).contains(n) && n.fract() == 0.0 =>
        {
            Some(*n as i64)
        }
        _ => None,
    }
}
fn number(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::Real(_))
}
fn ms(v: &Value) -> bool {
    count(v).is_some() || matches!(v,Value::Real(n) if n.is_finite() && *n>=0.0)
}
fn relative(v: &Value) -> bool {
    v.as_str().is_some_and(|p| {
        !p.is_empty()
            && !p.starts_with('/')
            && !(p.as_bytes().get(1) == Some(&b':') && p.as_bytes()[0].is_ascii_alphabetic())
            && !p.split(['/', '\\']).any(|s| s == "..")
    })
}
fn nullable(v: &Value, key: &str, check: fn(&Value) -> bool) -> bool {
    v.get(key).is_some_and(|x| x.is_null() || check(x))
}
fn list(v: &Value, check: fn(&Value) -> bool) -> bool {
    v.as_array().is_some_and(|a| a.iter().all(check))
}
fn export(v: &Value) -> bool {
    nullable(v, "commit", string)
        && string(&v["source"])
        && nullable(v, "squealVersion", string)
        && nullable(v, "keyFormat", number)
        && nullable(v, "distance", number)
}
fn project(v: &Value) -> bool {
    string(&v["project"])
        && string(&v["runner"])
        && v["full"].as_bool().is_some()
        && list(&v["reasons"], string)
        && list(&v["selected"], |f| {
            relative(&f["path"]) && string(&f["reason"]) && ms(&f["estimatedMs"])
        })
        && list(&v["kept"], relative)
        && count(&v["keptCount"]).is_some()
        && count(&v["unknownDurations"]).is_some()
        && v.get("cwd").is_none_or(string)
}
fn shard(v: &Value) -> bool {
    count(&v["index"]).is_some()
        && count(&v["count"]).is_some()
        && ms(&v["estimatedMs"])
        && list(&v["files"], |f| {
            string(&f["project"]) && relative(&f["path"])
        })
}
