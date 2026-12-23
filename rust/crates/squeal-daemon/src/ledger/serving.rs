//! 032-393 (032 D15, decision 22294): one private time per worktree, written
//! only inside the serving engine's registration transaction. Like 0.1.812's
//! first heartbeat at registration, it ends a consumer's told-start grace and
//! nothing else. It is not a heartbeat, `since`, a stop fact, liveness or a
//! claim that anything was validated. Never write it from a history slot,
//! bind, Ping, stopped notice or idle cleanup.
use rusqlite::{OptionalExtension, Result, Transaction};
use squeal_json::MAX_SAFE_INTEGER;
use std::time::{SystemTime, UNIX_EPOCH};

/// Decimal epoch ms; anything longer is malformed.
const MAX_BYTES: i64 = 16;

fn key(id: &str) -> String {
    super::key(id, "serving")
}

/// Call inside the registration job, before `register` and in the same
/// transaction, so any later failure in the job rolls it back too. Samples
/// the wall clock here, never the caller's earlier time.
/// An unrepresentable clock writes nothing; it never fails the registration.
pub fn serving(tx: &Transaction<'_>, id: &str) -> Result<()> {
    let Some(at) = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .filter(|ms| *ms <= MAX_SAFE_INTEGER)
    else {
        return Ok(());
    };
    super::put(tx, &key(id), &at.to_string())
}

/// Read in the caller's snapshot. Missing, non-text, oversized, invalidly
/// encoded or malformed rows are `None`: the grace then runs its full length,
/// as before 393. SQL errors are returned.
pub(crate) fn served(tx: &Transaction<'_>, id: &str) -> Result<Option<i64>> {
    // Bytes, not `String`: a STRICT TEXT value can still hold invalid UTF-8.
    let raw: Option<Option<Vec<u8>>> = tx
        .query_row(
            "SELECT CASE WHEN typeof(value)='text' AND length(CAST(value AS BLOB)) <= ?2
                    THEN CAST(value AS BLOB) END FROM meta WHERE key=?1",
            (key(id), MAX_BYTES),
            |r| r.get(0),
        )
        .optional()?;
    Ok(raw.flatten().and_then(|b| decode(&b)))
}

fn decode(b: &[u8]) -> Option<i64> {
    if b.is_empty() || !b.iter().all(u8::is_ascii_digit) || (b.len() > 1 && b[0] == b'0') {
        return None;
    }
    // All ASCII digits, at most 16 of them: valid UTF-8 and within i64.
    std::str::from_utf8(b)
        .ok()?
        .parse::<i64>()
        .ok()
        .filter(|n| (0..=MAX_SAFE_INTEGER).contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::{Connection, types::Value as Sql};

    /// A loose `meta`, unlike Main's STRICT one, so every storage class shows.
    fn read(value: Option<Sql>) -> Result<Option<i64>> {
        let mut db = Connection::open_in_memory()?;
        db.execute_batch("CREATE TABLE meta(key TEXT PRIMARY KEY, value)")?;
        let tx = db.transaction()?;
        if let Some(v) = value {
            tx.execute("INSERT INTO meta VALUES ('dev.ledger.w.serving', ?)", [v])?;
        }
        served(&tx, "w")
    }

    #[test]
    fn only_a_plain_bounded_decimal_counts() {
        assert_eq!(read(Some(Sql::Text("11".into()))).unwrap(), Some(11));
        assert_eq!(read(Some(Sql::Text("0".into()))).unwrap(), Some(0));
        let max = MAX_SAFE_INTEGER.to_string();
        assert_eq!(read(Some(Sql::Text(max))).unwrap(), Some(MAX_SAFE_INTEGER));
        for bad in [
            None,
            Some(Sql::Null),
            Some(Sql::Integer(11)),
            Some(Sql::Real(11.0)),
            Some(Sql::Blob(b"11".to_vec())),
            Some(Sql::Blob(vec![0xff; 70_000])),
            Some(Sql::Text(String::new())),
            Some(Sql::Text("1".repeat(17))),
            Some(Sql::Text("1".repeat(1 << 20))),
            Some(Sql::Text("-1".into())),
            Some(Sql::Text("+1".into())),
            Some(Sql::Text("01".into())),
            Some(Sql::Text("1e3".into())),
            Some(Sql::Text("9007199254740992".into())),
            Some(Sql::Text("\u{0}1".into())),
        ] {
            assert_eq!(read(bad.clone()).unwrap(), None, "{bad:?}");
        }
    }

    /// Main's STRICT `meta` still stores invalid UTF-8 as TEXT through a cast.
    #[test]
    fn invalid_text_encoding_in_strict_meta_is_no_witness() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT")
            .unwrap();
        let tx = db.transaction().unwrap();
        for raw in ["x'ff'", "x'3131ff'", "x'ff31'", "x'c0b1'", "x'31ed'"] {
            tx.execute(
                &format!(
                    "INSERT OR REPLACE INTO meta VALUES ('dev.ledger.w.serving', CAST({raw} AS TEXT))"
                ),
                [],
            )
            .unwrap();
            let kind: String = tx
                .query_row("SELECT typeof(value) FROM meta", [], |r| r.get(0))
                .unwrap();
            assert_eq!(kind, "text", "{raw}");
            assert_eq!(served(&tx, "w").unwrap(), None, "{raw}");
        }
        tx.execute("UPDATE meta SET value='11'", []).unwrap();
        assert_eq!(served(&tx, "w").unwrap(), Some(11));
    }

    #[test]
    fn a_genuine_sql_error_is_returned() {
        let mut db = Connection::open_in_memory().unwrap();
        let tx = db.transaction().unwrap();
        assert!(served(&tx, "w").is_err(), "no meta table");
    }

    #[test]
    fn the_write_samples_the_clock_inside_the_call() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT")
            .unwrap();
        let tx = db.transaction().unwrap();
        let wall = || {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64
        };
        let before = wall();
        serving(&tx, "w").unwrap();
        let after = wall();
        let at = served(&tx, "w").unwrap().unwrap();
        assert!(
            (before..=after).contains(&at),
            "{before} <= {at} <= {after}"
        );
    }
}
