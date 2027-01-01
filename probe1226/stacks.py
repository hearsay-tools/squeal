"""PROBE BRANCH ONLY (032-706). perf script | stacks.py <hooks> : processor time inside hooks, by function, with what it called."""
import collections, re, sys
total = collections.Counter(); own = collections.Counter(); inside = other = 0; stack = []
def name(l):
    m = re.match(r'\s+[0-9a-f]+ (.*?)(?:\+0x[0-9a-f]+)?(?: \(.*\))?$', l)
    return re.sub(r'::h[0-9a-f]{16}$', '', m[1]) if m else l.strip()
def end():
    global inside, other, stack
    if stack:
        if any('hook' in f and '::run' in f for f in stack) or any('Service>::answer' in f or 'Service::answer' in f for f in stack):
            inside += 1; own[stack[0]] += 1
            for f in set(stack): total[f] += 1
        else: other += 1
    stack = []
for l in sys.stdin:
    if not l.strip(): end()
    elif l[0].isspace(): stack.append(name(l))
end()
hooks, ms = int(sys.argv[1]), lambda n: n / 1999 * 1000 / int(sys.argv[1])
print(f'inside hooks {ms(inside):.1f} ms per hook, beside them {ms(other):.1f}')
print('with what it called'); [print(f'{ms(n):7.1f}  {f[:170]}') for f, n in total.most_common(110)]
print('own'); [print(f'{ms(n):7.1f}  {f[:150]}') for f, n in own.most_common(40)]
