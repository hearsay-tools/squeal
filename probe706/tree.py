"""PROBE BRANCH ONLY (032-1413). perf script -F comm,tid,time,ip,sym | tree.py <marks file> <scene>
Seconds of processor time of each scene: by program, by thread of the daemon, and a tree of calls for the engine threads
by phase (until listed, until calm)."""
import collections
import json
import re
import sys

HZ = 299
marks = [json.loads(l) for l in open(sys.argv[1]) if json.loads(l)['scene'] == sys.argv[2]]
at = {m['what']: m['at'] for m in marks if m['what'] != 'on the way'}
by = collections.Counter()


class Node:
    __slots__ = ('n', 'own', 'kids')

    def __init__(self):
        self.n, self.own, self.kids = 0, 0, {}


roots = collections.defaultdict(Node)
own = collections.defaultdict(collections.Counter)
inside = collections.defaultdict(collections.Counter)
DULL = re.compile(r'^(core::|std::|__rust|<?alloc::boxed|start_thread|__clone|main$|_start|\[unknown\]|<core::|<std::|entry_SYSCALL|do_syscall|x64_sys_call|asm_|_raw_spin)')


def name(line):
    m = re.match(r'\s+[0-9a-f]+ (.*?)(?:\+0x[0-9a-f]+)?(?: \(.*\))?$', line)
    s = m[1] if m else line.strip()
    return re.sub(r'::h[0-9a-f]{16}$', '', s)


def end(who, t, stack):
    if who is None:
        return
    whole, who = who, re.sub(r'-[0-9a-f]{5,}$', '-', who)
    by[whole if who == 'engine-' else who] += 1
    if not (who.startswith('engine-') or who.endswith('-') or who in WATCH):
        return
    phase = 'until listed' if t < at['listed'] else 'hooks' if t < at['hooks'] else 'until calm'
    group = 'engines' if who.startswith('engine-') else who
    for key in ((group, phase), (whole, 'all')) if group == 'engines' else ((group, 'all'),):
        if stack:
            own[key][stack[0]] += 1
        for f in set(stack):
            inside[key][f] += 1
        node = roots[key]
        node.n += 1
        last = None
        for f in reversed(stack):
            if f == last or DULL.match(f):
                continue
            last = f
            node = node.kids.setdefault(f, Node())
            node.n += 1
        node.own += 1


WATCH = {'main', 'shared-walks', 'writer-code.sql', 'writer-store.sq', 'cleaner', 'clone-writer', 'clone-call', 'clone-owner', 'squeal', 'runner-host', 'decode'}
who, t, stack = None, 0.0, []
for line in sys.stdin:
    if not line.strip():
        end(who, t, stack)
        who, stack = None, []
    elif line[0].isspace() and who is not None:
        stack.append(name(line))
    else:
        end(who, t, stack)
        m = re.match(r'\s*(.*?)\s+\d+\s+([0-9.]+):\s*$', line)
        who, t, stack = (m[1], float(m[2]), []) if m else (None, 0.0, [])
end(who, t, stack)
sec = lambda n: n / HZ
print('phases', {k: round(v - at['start'], 1) for k, v in at.items()})
print('seconds of processor time by thread name, whole machine')
for w, n in by.most_common(40):
    if not w.startswith('swapper'):
        print(f'{sec(n):8.1f}  {w}')


def show(node, depth, least):
    for f, kid in sorted(node.kids.items(), key=lambda x: -x[1].n):
        if sec(kid.n) >= least:
            print(f'{sec(kid.n):7.2f} {"  " * depth}{f[:170]}' + (f'  [own {sec(kid.own):.2f}]' if sec(kid.own) >= least else ''))
            show(kid, depth + 1, least)


for key, node in sorted(roots.items(), key=lambda x: -x[1].n):
    if sec(node.n) < 1.5:
        continue
    print(f'\n--- {key[0]}, {key[1]}: {sec(node.n):.1f} s')
    if key[1] != 'all' or key[0] != 'engines':
        show(node, 0, max(0.15, sec(node.n) / (150 if key[0] == 'engines' else 60)))
    print('  with all it called')
    for f, k in inside[key].most_common(110 if key[0] == 'engines' else 40):
        print(f'{sec(k):8.2f}  {f[:170]}')
    print('  own')
    for f, k in own[key].most_common(30 if key[0] == 'engines' else 12):
        print(f'{sec(k):8.2f}  {f[:150]}')
