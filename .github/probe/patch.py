import sys, pathlib
label = sys.argv[1]; d = pathlib.Path('rust/crates/squeal-daemon/src')
def sub(p, old, new):
    s = p.read_text(); assert s.count(old) == 1, (str(p), old, s.count(old)); p.write_text(s.replace(old, new))
line = 'let (whole, rows) = (committed - start, db.total_changes() - before);'
sub(d/'writer/transaction.rs', line, line + '''
                    let to = "/home/runner/w/rows"; // the daemon starts without its caller's environment
                    if std::path::Path::new("/home/runner/w").is_dir() {
                        use std::io::Write as _;
                        let _ = writeln!(std::fs::OpenOptions::new().append(true).create(true).open(to).unwrap(), "{} rows {} {}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64(), rows, job.kind);
                    }''')
if label == 'skip':
    sub(d/'journal/mod.rs', '&& (changed || restore.is_some() || lost || candidate)', '&& (false && (changed || restore.is_some() || lost || candidate))')
