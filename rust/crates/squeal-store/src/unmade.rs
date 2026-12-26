use rusqlite::Connection;
use std::{fs, io, path::Path};

/// Nothing was ever kept in the store at `path`, which `db` has open: its
/// creation did not begin, or it was cut off after the first page, by a kill or
/// a loss of power (032-703). A store with a version, a table or a second page is
/// somebody's. The file says how many pages there are: `page_count` believes the
/// first one.
pub fn unmade(db: &Connection, path: &Path) -> io::Result<bool> {
    let sql = "SELECT user_version=0 AND NOT EXISTS (SELECT 1 FROM sqlite_schema)
         FROM pragma_user_version";
    let empty = db.query_row(sql, [], |r| r.get(0));
    let size = fs::metadata(path)?.len();
    Ok(empty.map_err(io::Error::other)? && size <= 4096)
}
