"""Keeps the functions of the daemon's store work apart in a profile."""
import re, sys
from pathlib import Path
src = Path(sys.argv[1]) / 'crates/squeal-daemon/src'
n = 0
for d in ('inventory', 'journal', 'results', 'ledger', 'writer', 'test_news', 'hook_read'):
    for f in src.glob(d + '/**/*.rs'):
        if 'tests' in f.parts or f.name == 'tests.rs':
            continue
        out = []
        for line in f.read_text().splitlines(keepends=True):
            m = re.match(r'(\s*)(pub(\([^)]*\))? )?fn \w+', line)
            if m and not line.rstrip().endswith(';') and '#[inline' not in (out[-1] if out else ''):
                out.append(m[1].lstrip('\n') + '#[inline(never)]\n')
                n += 1
            out.append(line)
        f.write_text(''.join(out))
print(n, 'functions')
