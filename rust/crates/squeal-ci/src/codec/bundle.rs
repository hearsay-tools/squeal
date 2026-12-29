use squeal_json::{Value, parse};

pub fn read_bundle(bytes: &[u8]) -> Result<Value, String> {
    decoded_bundle(super::gunzip(bytes))
}

/// Bound automatic downloads without changing the explicit import command.
pub fn read_bundle_limited(bytes: &[u8], limit: usize) -> Result<Value, String> {
    match super::gunzip_limited(bytes, limit) {
        Err(why) if why == super::TOO_LARGE => Err(format!(
            "unpacked CI export exceeds the limit of {limit} bytes"
        )),
        data => decoded_bundle(data),
    }
}

pub(crate) fn read_proof_bundle(bytes: &[u8]) -> Result<Value, String> {
    decoded_bundle(super::decode_members(bytes, true))
}

fn decoded_bundle(data: Result<Vec<u8>, String>) -> Result<Value, String> {
    let data = data.map_err(|_| "not a gzipped JSON file")?;
    let value = parse(&String::from_utf8_lossy(&data)).map_err(|_| "not a gzipped JSON file")?;
    parse_bundle(value)
}
fn strings(v: &Value) -> bool {
    v.as_array()
        .is_some_and(|a| a.iter().all(|x| x.as_js_str().is_some()))
}
fn text(v: &Value, keys: &[&str]) -> bool {
    keys.iter().all(|k| v[*k].as_js_str().is_some())
}
fn number(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::Real(_))
}
fn header(h: &Value) -> bool {
    text(h, &["squealVersion"])
        && number(&h["keyFormat"])
        && h.get("commit")
            .is_some_and(|c| c.is_null() || c.as_js_str().is_some())
        && h["dirty"].as_bool().is_some()
        && number(&h["createdAt"])
        && matches!(h["source"]["kind"].as_str(), Some("local" | "github"))
}
fn environment(v: &Value) -> bool {
    text(v, &["project", "hash"])
        && v.get("descriptor")
            .is_some_and(|d| d.is_null() || d.as_object().is_some())
        && v.get("testPatterns").is_none_or(|t| {
            t.get("cwd").is_none_or(|s| s.as_str().is_some())
                && strings(&t["include"])
                && t.get("exclude").is_none_or(strings)
                && ["dot", "unsupported"]
                    .iter()
                    .all(|k| t.get(k).is_none_or(|s| s.as_bool().is_some()))
        })
}
fn file(v: &Value) -> bool {
    text(v, &["project", "path", "key"])
        && v.get("closure").is_some_and(|c| {
            c.is_null()
                || (strings(&c["paths"])
                    && c["complete"].as_bool().is_some()
                    && text(c, &["method"]))
        })
        && v["observed"].as_object().is_some_and(|o| {
            o.iter().all(|(k, list)| {
                matches!(
                    k.as_str(),
                    Some("observed" | "observedDirect" | "observedModules")
                ) && strings(list)
            })
        })
        && v.get("keyParts")
            .is_none_or(|k| text(k, &["dependencies", "runtime"]))
}
fn startup(v: &Value) -> bool {
    text(v, &["project"]) && strings(&v["paths"])
}
fn result(v: &Value) -> bool {
    text(v, &["project", "testPath", "key"])
        && matches!(v["kind"].as_str(), Some("test" | "file" | "setup"))
        && v.get("fullName")
            .is_some_and(|n| n.as_js_str().is_some() || (n.is_null() && v["kind"] != "test"))
        && v.get("location").is_some_and(|l| {
            l.is_null() || (text(l, &["path"]) && number(&l["line"]) && number(&l["column"]))
        })
        && matches!(v["outcome"].as_str(), Some("pass" | "skip"))
        && number(&v["durationMs"])
}
pub fn parse_bundle(v: Value) -> Result<Value, String> {
    if v.as_object().is_none() {
        return Err("not a Squeal results export".into());
    }
    if v["format"] != "squeal-results/1" {
        return Err(format!(
            "unknown format {}; this Squeal reads squeal-results/1",
            v["format"].as_str().unwrap_or("none")
        ));
    }
    if !header(&v["header"]) {
        return Err("its header is malformed".into());
    }
    for (name, test) in [
        ("environments", environment as fn(&Value) -> bool),
        ("testFiles", file),
        ("observedStartup", startup),
        ("results", result),
    ] {
        if !v[name].as_array().is_some_and(|a| a.iter().all(test)) {
            return Err(format!("its {name} are malformed"));
        }
    }
    if v.get("projectDiscovery").is_some_and(|d| {
        !d.as_object()
            .is_some_and(|o| o.iter().all(|(_, list)| strings(list)))
    }) {
        return Err("its projectDiscovery is malformed".into());
    }
    Ok(v)
}

#[test]
fn a_shared_bundle_explains_a_limit_across_gzip_members_before_parsing() {
    let mut bytes = super::gzip(b"{}");
    bytes.extend(super::gzip(b"  "));
    assert_eq!(read_bundle_limited(&bytes, 4), read_bundle(&bytes));
    assert_eq!(
        read_bundle_limited(&bytes, 3).unwrap_err(),
        "unpacked CI export exceeds the limit of 3 bytes"
    );
}
