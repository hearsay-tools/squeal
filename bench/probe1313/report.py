"""report.py <perf script text> <out>: ms per part of a plan. Each sample goes to the innermost listed source line of our crate and to its leaf symbol."""
import collections, re, sys
stacks, cur = [], []
for line in open(sys.argv[1], errors='replace'):
    if not line.strip():
        if cur: stacks.append(cur); cur = []
    elif line[0].isspace(): cur.append(line.strip())
if cur: stacks.append(cur)
def names(s): return [re.sub(r'^[0-9a-f]+ ', '', l) for l in s]
inside = [names(s) for s in stacks]
inside = [s for s in inside if any('refresh_for' in l for l in s)]
n = len(inside); self_, incl = collections.Counter(), collections.Counter()
clean = lambda l: re.sub(r'\+0x[0-9a-f]+.*|::h[0-9a-f]{16}| \(.*', '', l)
for s in inside:
    top = [clean(l) for l in s]; self_[top[0]] += 1
    for f in set(top[:next(i for i, l in enumerate(top) if 'refresh_for' in l) + 1]): incl[f] += 1
with open(sys.argv[2], 'w') as o:
    o.write(f'samples in refresh_for {n} of {len(stacks)}\n\nSELF\n')
    for k, v in self_.most_common(60): o.write(f'{100 * v / n:5.1f} {k[:180]}\n')
    o.write('\nWITH CALLED\n')
    for k, v in incl.most_common(120): o.write(f'{100 * v / n:5.1f} {k[:180]}\n')
