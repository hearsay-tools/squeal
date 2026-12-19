//! The shared history read model for `failures` and `why` (including kept failures).
use squeal_json::{Object, Value, object};
use squeal_states::model::{CheckId, Kind};
use squeal_store::{Row, Snapshot, StoreError, Stored};
use squeal_text::check::{CheckId as Name, format_check};

pub type Read<T> = Result<T, StoreError>;
pub fn field(row: &Row, key: &str) -> Value {
    match row.get(key) {
        Some(Stored::Text(s)) => s.into(),
        Some(Stored::Integer(n)) => (*n).into(),
        Some(Stored::Real(n)) => (*n).into(),
        _ => Value::Null,
    }
}
pub fn location(row: &Row) -> Value {
    let path = field(row, "location_path");
    if path.is_null() {
        return Value::Null;
    }
    object! {"path" => path,"line" => field(row,"location_line"),"column" => field(row,"location_column")}
}
pub fn str_of(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
pub fn array(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Int(n) => Some(*n as f64),
        Value::Real(n) => Some(*n),
        _ => None,
    }
}
pub fn timestamp(v: &Value) -> String {
    squeal_zone::iso::iso_string(number(v).unwrap_or_default()).unwrap_or_default()
}
pub fn check(v: &Value) -> CheckId {
    CheckId {
        kind: Kind::of(str_of(&v["kind"])).unwrap_or(Kind::File),
        project: str_of(&v["project"]).into(),
        test_path: str_of(&v["testPath"]).into(),
        full_name: v["fullName"].as_str().map(String::from),
    }
}
pub fn name(c: &CheckId) -> String {
    let project = (&c.project).into();
    let test_path = (&c.test_path).into();
    let name = match c.kind {
        Kind::Test => Name::Test {
            project,
            test_path,
            full_name: c.full_name.as_deref().unwrap_or_default().into(),
        },
        Kind::File => Name::File { project, test_path },
        Kind::Setup => Name::Setup { project, test_path },
    };
    format_check(&name).to_string_lossy().into_owned()
}
pub fn meta(s: &Snapshot<'_>, key: &str) -> Read<Value> {
    Ok(s.meta(key)?
        .and_then(|v| squeal_json::parse(&v).ok())
        .unwrap_or(Value::Null))
}
pub fn roots(s: &Snapshot<'_>) -> Read<Value> {
    let mut o = Object::new();
    for row in s.select("worktrees", &["id", "root"], "ORDER BY id", [])? {
        o.insert(str_of(&field(&row, "id")), field(&row, "root"));
    }
    Ok(o.into())
}
pub fn kept(s: &Snapshot<'_>) -> Read<Vec<Value>> {
    let Value::Array(mut v) = meta(s, "replaced-failures")? else {
        return Ok(vec![]);
    };
    v.retain(|e| {
        let c = &e["check"];
        let p = &e["provenance"];
        let by = &e["replacedBy"];
        [
            &c["project"],
            &c["testPath"],
            &c["kind"],
            &e["key"],
            &p["runId"],
            &p["worktreeId"],
            &by["runId"],
            &by["worktreeId"],
        ]
        .iter()
        .all(|v| v.as_js_str().is_some())
            && [
                &p["recordedAt"],
                &p["revision"],
                &by["recordedAt"],
                &e["durationMs"],
            ]
            .iter()
            .all(|v| number(v).is_some())
            && matches!(e.get("failureId"), Some(Value::Null | Value::String(_)))
            && matches!(
                e.get("loadPerCpu"),
                Some(Value::Null | Value::Real(_) | Value::Int(_))
            )
    });
    v.reverse();
    v.sort_by_key(|e| std::cmp::Reverse(e["provenance"]["recordedAt"].as_i64()));
    Ok(v)
}
pub fn failure_text(s: &Snapshot<'_>, id: &Value) -> Read<(Value, Value)> {
    if let Some(id) = id.as_str()
        && let Some(row) = s
            .select("failure_texts", &["summary", "errors"], "WHERE id=?", [id])?
            .first()
    {
        return Ok((
            field(row, "summary"),
            s.json("errors", str_of(&field(row, "errors")))?,
        ));
    }
    Ok((Value::Null, Value::Null))
}
const COLUMNS: &[&str] = &[
    "key",
    "outcome",
    "duration_ms",
    "location_path",
    "location_line",
    "location_column",
    "fingerprint",
    "failure_id",
    "worktree_id",
    "revision",
    "commit_sha",
    "dirty",
    "run_id",
    "recorded_at",
];
pub fn stored(s: &Snapshot<'_>, c: &CheckId, rowid: i64) -> Read<Value> {
    let rows = s.select("results", COLUMNS, "WHERE rowid=?", [rowid])?;
    let row = &rows[0];
    let get = |k| field(row, k);
    let (summary, errors) = failure_text(s, &get("failure_id"))?;
    let provenance = object! {
        "worktreeId" => get("worktree_id"),
        "revision" => get("revision"),
        "commit" => get("commit_sha"),
        "dirty" => get("dirty")==1,
        "runId" => get("run_id"),
        "recordedAt" => get("recorded_at")
    };
    Ok(object! {
        "check" => c.json(),
        "key" => get("key"),
        "outcome" => get("outcome"),
        "durationMs" => get("duration_ms"),
        "location" => location(row),
        "fingerprint" => get("fingerprint"),
        "summary" => summary,
        "errors" => array(&errors),
        "provenance" => provenance
    })
}
pub fn position(location: &Value, frame: &Value) -> String {
    let place = |v: &Value| {
        let mut p = format!(
            "{}:{}",
            str_of(&v["path"]),
            v["line"].as_i64().unwrap_or_default()
        );
        if let Some(c) = v["column"].as_i64() {
            p.push_str(&format!(":{c}"));
        }
        p
    };
    let mut at = place(location);
    if !frame.is_null() {
        at.push_str(&format!(", called from {}", place(frame)));
    }
    at
}
pub fn where_text(d: &Value, p: &Value, root: &Value) -> String {
    let wt = str_of(&p["worktreeId"]);
    if d["worktreeId"] == wt {
        format!("{} (this worktree)", str_of(&d["worktreeRoot"]))
    } else {
        root.as_str()
            .map(String::from)
            .unwrap_or_else(|| format!("removed worktree {wt}"))
    }
}
