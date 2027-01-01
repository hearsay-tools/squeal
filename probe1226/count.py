"""PROBE BRANCH ONLY (032-706). count.py <crates>: one line for each read of the results of a worktree: how many test files it read from the store."""
import sys
p = sys.argv[1] + '/squeal-daemon/src/test_news/cache.rs'; s = open(p).read()
a = '''        #[cfg(test)]
        let fetched = witnesses.len();
'''
assert s.count(a) == 1
s = s.replace(a, '''        let fetched = witnesses.len();
        if fetched > 0 {
            use std::io::Write;
            let line = format!("{} {}\\n", fetched, std::thread::current().name().unwrap_or("?"));
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open("/home/runner/decodes") { let _ = f.write_all(line.as_bytes()); }
        }
''')
open(p, 'w').write(s)
