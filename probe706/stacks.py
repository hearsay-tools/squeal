"""PROBE BRANCH ONLY (032-706). perf script -F comm,pid,tid,ip,sym | stacks.py <pairs of a prompt and a Stop>
Processor time of the whole machine for each pair: by program and thread, and for the busiest threads by function."""
import collections
import re
import sys

pairs = int(sys.argv[1])
by = collections.Counter()
inside = collections.defaultdict(collections.Counter)
own = collections.defaultdict(collections.Counter)
who, stack = None, []


def name(line):
    m = re.match(r'\s+[0-9a-f]+ (.*?)(?:\+0x[0-9a-f]+)?(?: \(.*\))?$', line)
    return re.sub(r'::h[0-9a-f]{16}$', '', m[1]) if m else line.strip()


def end():
    global who, stack
    if who:
        by[who] += 1
        if stack:
            own[who][stack[0]] += 1
            for f in set(stack):
                inside[who][f] += 1
    who, stack = None, []


for line in sys.stdin:
    if not line.strip():
        end()
    elif line[0].isspace() and who:
        stack.append(name(line))
    else:
        end()
        m = re.match(r'\s*(.*?)\s+\d+(?:/\d+)?\s*$', line)
        who = m[1] if m else line.strip()
end()
ms = lambda n: n / 999 * 1000 / pairs
print('ms for each prompt and Stop together, by thread')
for w, n in by.most_common(25):
    print(f'{ms(n):8.1f}  {w}')
for w, n in by.most_common(7):
    if w.startswith('swapper'):
        continue
    print(f'\n--- {w}: {ms(n):.1f} ms, with what it called')
    for f, k in inside[w].most_common(75):
        print(f'{ms(k):8.1f}  {f[:180]}')
    print('  own')
    for f, k in own[w].most_common(22):
        print(f'{ms(k):8.1f}  {f[:150]}')
