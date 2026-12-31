//! What a pass over all files reads of the stored counts (032-1271).
use squeal_code_pass::{count::COUNTER_VERSION, pass::*, store::Store};
use squeal_keys::files::ObjectFormat::Sha1;

const TEXT: usize = 8192;

/// Of files with a stored count each, beside others that no file has.
fn put(db: &Store, blob: &str, language: &str) {
    let functions = format!("[{}]", " ".repeat(TEXT - 2));
    let sql = "INSERT INTO counts VALUES(?,?,?,?,'[]',1)";
    let row = rusqlite::params![blob, language, COUNTER_VERSION, functions];
    db.connection().execute(sql, row).unwrap();
}
fn source(n: usize) -> (String, Source) {
    let text = format!("export const n{n} = {n}\n");
    let source = Source::bytes(text.as_bytes(), Sha1);
    (text, source)
}
fn report(db: &Store, pass: &mut Pass) -> (Report, Vec<String>) {
    let mut read = Vec::new();
    let done = pass.run(db, &Policy::default(), 0, 0, |path| {
        read.push(path.to_owned());
        let n = path.trim_start_matches('f').split('.').next().unwrap();
        Read::Bytes(source(n.parse().unwrap()).0.into_bytes())
    });
    read.sort();
    (done.unwrap().unwrap(), read)
}

#[test]
fn a_first_pass_counts_what_has_no_count_in_its_language_only() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut pass = Pass::new("w", Sha1);
    for n in 0..4 {
        pass.update(&format!("f{n}.ts"), Some(source(n).1), 0);
    }
    pass.update("f0.js", Some(source(0).1), 0);
    put(&db, &source(0).1.blob, "typescript");
    put(&db, &source(1).1.blob, "typescript");
    put(&db, &source(2).1.blob, "python");
    let (report, read) = report(&db, &mut pass);
    assert_eq!(read, ["f0.js", "f2.ts", "f3.ts"]);
    assert_eq!((report.files, report.counted), (5, 3));
}

/// All that a worktree has, except where its counts came from.
pub(super) fn rows_of(db: &Store, w: &str) -> Vec<String> {
    let mut rows = Vec::new();
    for sql in [
        "SELECT path||' '||qualified_name||' '||occurrence||' '||measure||' '||outcome||' '||
         coalesce(value,'-')||' '||threshold||' '||blob||' '||counted_at||' '||changed_at
         FROM states JOIN checks ON check_id=id WHERE worktree_id=? ORDER BY 1",
        "SELECT path||' '||blob||' '||language||' '||size||' '||revision||' '||too_big
         FROM files WHERE worktree_id=? ORDER BY 1",
        "SELECT value FROM meta, (SELECT ? AS w)
         WHERE key IN ('pass:'||w,'uncountable:'||w) ORDER BY key",
    ] {
        let mut stmt = db.connection().prepare(sql).unwrap();
        let read = stmt.query_map([w], |r| r.get::<_, String>(0)).unwrap();
        rows.extend(read.map(Result::unwrap));
    }
    rows
}

#[test]
fn a_worktree_filled_from_the_counts_of_another_has_the_same_rows() {
    let text = |n: usize| match n % 4 {
        0 => format!("function a{n}(x){{return x&&{n}||x}}\nfunction b(){{}}\n"),
        1 => format!("const c = () => {n}\nconst c2 = c\n"),
        2 => "export {}\n".to_owned(),
        _ => format!("function broken{n}( {{\n"),
    };
    let fill = |peer: bool| {
        let dir = tempfile::tempdir().unwrap();
        let db = Store::create_scratch(dir.path()).unwrap();
        let policy = Policy {
            threshold: 1,
            ..Policy::default()
        };
        let mut counted = Vec::new();
        for w in ["peer", "w"].into_iter().skip(usize::from(!peer)) {
            let mut pass = Pass::new(w, Sha1);
            for n in 0..40 {
                let path = format!("{n}.{}", if n % 8 < 4 { "ts" } else { "js" });
                pass.update(&path, Some(Source::bytes(text(n).as_bytes(), Sha1)), 0);
            }
            let read = |path: &str| {
                let n = path.split('.').next().unwrap().parse().unwrap();
                Read::Bytes(text(n).into_bytes())
            };
            let report = pass.run(&db, &policy, 0, 0, read).unwrap().unwrap();
            counted.push(report.counted);
        }
        let rows = rows_of(&db, "w");
        (counted, rows)
    };
    let (itself, expected) = fill(false);
    let (after_peer, rows) = fill(true);
    assert_eq!(after_peer, [itself[0], 0]);
    assert!(rows.iter().any(|r| r.contains(" fail ")), "{rows:?}");
    assert_eq!(rows, expected);
}

/// SQLite takes the whole record, with its long text, at each step of a search
/// by key in this table.
#[cfg(target_os = "linux")]
#[test]
fn a_first_pass_reads_the_text_of_its_own_files_once() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    db.connection()
        .execute_batch("PRAGMA synchronous=OFF; BEGIN")
        .unwrap();
    let mut pass = Pass::new("w", Sha1);
    for n in 0..2000 {
        let source = source(n).1;
        put(&db, &source.blob, "typescript");
        if n < 500 {
            pass.update(&format!("f{n}.ts"), Some(source), 0);
        }
    }
    db.connection()
        .execute_batch("COMMIT; PRAGMA wal_checkpoint(TRUNCATE); PRAGMA cache_size=-2000")
        .unwrap();
    let bytes = || {
        let io = std::fs::read_to_string("/proc/thread-self/io").unwrap();
        let line = io.lines().next().unwrap();
        line["rchar: ".len()..].parse::<usize>().unwrap()
    };
    let before = bytes();
    let (report, read) = report(&db, &mut pass);
    let taken = bytes() - before;
    assert_eq!((report.files, report.counted, read.len()), (500, 0, 0));
    assert!(taken < 3 * 500 * TEXT, "{taken} bytes");
}
