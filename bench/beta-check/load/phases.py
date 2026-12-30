"""Processor time by function from `perf script`: phases.py <text> <saves>. Inclusive: a function counts once for each sample it is in."""
import collections, re, sys
saves, threads, incl, tops, total = int(sys.argv[2]), collections.Counter(), collections.Counter(), collections.Counter(), 0
HASH = re.compile(r'::h[0-9a-f]{16}$')
stack, comm = [], None
def done():
    global total
    if comm is None:
        return
    total += 1
    threads[comm] += 1
    names = [HASH.sub('', x) for x in stack]
    for x in set(names):
        incl[x] += 1
    mine = [x for x in names if 'squeal' in x and 'closure' not in x][:1]
    tops[mine[0] if mine else (names[-1] if names else '?')] += 1
for line in open(sys.argv[1], errors='replace'):
    if not line.strip():
        done(); stack, comm = [], None
    elif line[0].isspace():
        m = re.match(r'\s+[0-9a-f]+ (.*?)(?:\+0x[0-9a-f]+)?(?: \(.*\))?$', line)
        stack.append(m[1] if m else line.strip())
    else:
        comm = re.match(r'(.*?)\s+\d', line)[1]
done()
ms = lambda n: round(n * 1000 / 499 / saves, 1)
print('PHASE samples', total, 'ms per save', ms(total))
print('PHASE threads', [(k, ms(v)) for k, v in threads.most_common(14)])
for k, v in incl.most_common(260):
    if v * 200 < total:
        break
    print(f'PHASE inclusive {ms(v):8} ms {100 * v / total:5.1f}% {k[:170]}')
for k, v in tops.most_common(45):
    print(f'PHASE nearest {ms(v):8} ms {100 * v / total:5.1f}% {k[:170]}')
