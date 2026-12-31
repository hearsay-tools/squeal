"""The log of rig.py, one line for each step and build."""
import re, sys
rows, k = {}, None
for l in open(sys.argv[1]):
    l = l.rstrip()
    m = re.match(r'== (\S+) (\d) (.*?): daemon ([\d.]+) s, children ([\d.]+) s, wall ([\d.]+)', l)
    if m:
        k = m[3], m[1]; rows.setdefault(k, []).append(f'daemon {m[4]} children {m[5]} wall {m[6]}')
    elif '   passes ' in l:
        m = re.search(r'passes (\d+): cut (\d+), with rows (\d+).*?lane ([\d.]+).*middle ([\d.]+) ms, longest (\d+)', l)
        rows[k][-1] += f' | passes {m[1]} cut {m[2]} rows {m[3]} lane {m[4]} s, middle {m[5]} longest {m[6]} ms'
    elif '   steps ' in l:
        m = re.search(r'steps (\d+): judged none (\d+), unfinished (\d+), processor ([\d.]+)', l)
        rows[k][-1] += f' | steps {m[1]} none {m[2]} unfinished {m[3]} processor {m[4]} s'
for k in sorted(rows):
    print(*k, sep=' / '); print(*['   ' + r for r in rows[k]], sep='\n')
