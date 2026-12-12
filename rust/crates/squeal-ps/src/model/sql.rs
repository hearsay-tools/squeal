//! A store row as `node:sqlite` gives it to `work.ts` and `held-commands.ts`: columns by name,
//! INTEGER and REAL as numbers, and the column readers that throw on a type V1 does not allow.

use rusqlite::types::Value as Sql;
use rusqlite::{Connection, Params};
use squeal_json::{JsString, Value};

/// One row: its columns by name, in select order.
#[derive(Debug, Clone)]
pub struct Row(Vec<(String, Sql)>);

impl Row {
    /// `row[column]`; `None` where JavaScript reads `undefined`.
    pub fn get(&self, column: &str) -> Option<&Sql> {
        self.0.iter().find(|(c, _)| c == column).map(|(_, v)| v)
    }

    /// `num(row, column)`.
    pub fn num(&self, column: &str) -> Result<f64, String> {
        match self.get(column) {
            Some(Sql::Integer(n)) => Ok(*n as f64),
            Some(Sql::Real(x)) => Ok(*x),
            _ => Err(format!("{column} is not a number")),
        }
    }

    /// `str(row, column)`.
    pub fn text(&self, column: &str) -> Result<String, String> {
        match self.get(column) {
            Some(Sql::Text(t)) => Ok(t.clone()),
            _ => Err(format!("{column} is not text")),
        }
    }

    /// `numOrNull`.
    pub fn num_or_null(&self, column: &str) -> Result<Option<f64>, String> {
        match self.get(column) {
            Some(Sql::Null) => Ok(None),
            _ => self.num(column).map(Some),
        }
    }

    /// `strOrNull`.
    pub fn text_or_null(&self, column: &str) -> Result<Option<String>, String> {
        match self.get(column) {
            Some(Sql::Null) => Ok(None),
            _ => self.text(column).map(Some),
        }
    }
}

/// `error.message` of a `node:sqlite` error: SQLite's own message.
pub fn sqlite_message(error: &rusqlite::Error) -> String {
    match error {
        rusqlite::Error::SqliteFailure(_, Some(message)) => message.clone(),
        rusqlite::Error::SqliteFailure(failure, None) => {
            rusqlite::ffi::code_to_str(failure.extended_code.get()).to_owned()
        }
        other => other.to_string(),
    }
}

/// `db.prepare(sql).all(...params)`.
pub fn all(conn: &Connection, sql: &str, params: impl Params) -> Result<Vec<Row>, String> {
    let fail = |e: rusqlite::Error| sqlite_message(&e);
    let mut statement = conn.prepare(sql).map_err(fail)?;
    let names: Vec<String> = statement.column_names().map(str::to_owned).collect();
    let mut rows = statement.query(params).map_err(fail)?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(fail)? {
        let mut columns = Vec::with_capacity(names.len());
        for (i, name) in names.iter().enumerate() {
            columns.push((name.clone(), row.get::<_, Sql>(i).map_err(fail)?));
        }
        out.push(Row(columns));
    }
    Ok(out)
}

/// `db.prepare(sql).get(...params) ?? null`.
pub fn get(conn: &Connection, sql: &str, params: impl Params) -> Result<Option<Row>, String> {
    Ok(all(conn, sql, params)?.into_iter().next())
}

/// `JSON.parse(text)`, or V8's message for the `SyntaxError` it throws.
pub fn json_parse(text: &str) -> Result<Value, String> {
    squeal_json::parse(text).map_err(|_| {
        let units: Vec<u16> = text.encode_utf16().collect();
        squeal_policy::json_parse_error(&units)
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    })
}

/// A JSON number's value.
pub fn number_of(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

/// A JSON string's text, lossy only for a lone surrogate (which no comparison here matches).
pub fn text_of(value: &Value) -> Option<JsString> {
    value.as_js_str().cloned()
}
