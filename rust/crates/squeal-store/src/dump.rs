//! Every row of a store as typed JSON lines, as `test/contracts/store/row-dump.ts` writes
//! `rows.jsonl`: `{"db","table","row","decoded"?}`, tables in UTF-16 code-unit name order, rows
//! ordered by every column in declared order.

use std::fmt::Write as _;

use squeal_json::{Object, Value};

use crate::decode::{decode, encoding_of, object_or_array};
use crate::read::quote_identifier;
use crate::{Snapshot, StoreError, Stored};

/// JavaScript's `Number.MAX_SAFE_INTEGER`: a larger stored integer is not exact in JSON.
const MAX_SAFE_INTEGER: i64 = (1 << 53) - 1;

/// Every row of the store `snapshot` reads, one compact JSON line each (no newline).
pub fn rows(snapshot: &Snapshot<'_>) -> Result<Vec<String>, StoreError> {
    let conn = snapshot.connection();
    let mut statement = conn
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table'")
        .map_err(|e| snapshot.error(e))?;
    let mut tables = statement
        .query_map([], |row| row.get::<_, String>(0))
        .and_then(Iterator::collect::<Result<Vec<_>, _>>)
        .map_err(|e| snapshot.error(e))?;
    tables.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let mut lines = Vec::new();
    for table in &tables {
        table_rows(snapshot, table, &mut lines)?;
    }
    Ok(lines)
}

fn table_rows(
    snapshot: &Snapshot<'_>,
    table: &str,
    lines: &mut Vec<String>,
) -> Result<(), StoreError> {
    let conn = snapshot.connection();
    let columns = conn
        .prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")
        .and_then(|mut s| {
            s.query_map([table], |row| row.get::<_, String>(0))?
                .collect()
        })
        .map_err(|e| snapshot.error(e))?;
    let columns: Vec<String> = columns;
    let mut select = String::new();
    let mut order = String::new();
    for (i, column) in columns.iter().enumerate() {
        let comma = if i > 0 { ", " } else { "" };
        write!(select, "{comma}{} AS v{i}", quote_identifier(column)).expect("String write");
        write!(order, "{comma}v{i}").expect("String write");
    }
    let sql = format!(
        "SELECT {select} FROM {} ORDER BY {order}",
        quote_identifier(table)
    );
    let mut statement = conn.prepare(&sql).map_err(|e| snapshot.error(e))?;
    let stored = statement
        .query_map([], |row| {
            (0..columns.len())
                .map(|i| row.get_ref(i).map(Stored::from_ref))
                .collect::<Result<Vec<_>, _>>()
        })
        .and_then(Iterator::collect::<Result<Vec<_>, _>>)
        .map_err(|e| snapshot.error(e))?;
    for values in stored {
        lines.push(line(snapshot, table, &columns, &values)?);
    }
    Ok(())
}

fn line(
    snapshot: &Snapshot<'_>,
    table: &str,
    columns: &[String],
    values: &[Stored],
) -> Result<String, StoreError> {
    let kind = snapshot.kind();
    let mut row = Object::new();
    let mut decoded = Object::new();
    for (column, value) in columns.iter().zip(values) {
        let failed = |reason: String| StoreError::Decode {
            store: snapshot.store().to_owned(),
            column: format!("{}/{table}.{column}", kind.file_name()),
            reason,
        };
        row.insert(column.as_str(), typed(value).map_err(&failed)?);
        match encoding_of(kind, table, column) {
            Some(encoding) => {
                if let Some(form) = decode(value, encoding).map_err(&failed)? {
                    decoded.insert(column.as_str(), form);
                }
            }
            // A text column outside `ENCODED` that holds JSON means the list is stale.
            None => {
                if let Stored::Text(text) = value
                    && object_or_array(text).is_some()
                {
                    return Err(failed("holds JSON but is not in ENCODED".to_owned()));
                }
            }
        }
    }
    let mut line = Object::new();
    line.insert("db", kind.file_name());
    line.insert("table", table);
    line.insert("row", row);
    if !decoded.is_empty() {
        line.insert("decoded", decoded);
    }
    Ok(squeal_json::to_string(&Value::Object(line)))
}

/// A stored value tagged with its storage class: `null`, `{"integer":n}`, `{"real":x}`,
/// `{"text":s}` or `{"blob":"<lowercase hex>"}`.
fn typed(value: &Stored) -> Result<Value, String> {
    let (class, json) = match value {
        Stored::Null => return Ok(Value::Null),
        Stored::Integer(n) if n.unsigned_abs() > MAX_SAFE_INTEGER as u64 => {
            return Err(format!("integer {n} is not exact in JSON"));
        }
        Stored::Integer(n) => ("integer", Value::Int(*n)),
        Stored::Real(x) => ("real", Value::Real(*x)),
        Stored::Text(text) => ("text", Value::from(text.as_str())),
        Stored::Blob(bytes) => ("blob", Value::String(hex(bytes))),
    };
    let mut object = Object::new();
    object.insert(class, json);
    Ok(Value::Object(object))
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(out, "{byte:02x}").expect("String write");
    }
    out
}
