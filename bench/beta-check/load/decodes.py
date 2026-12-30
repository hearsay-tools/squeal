"""Reads trace1230.txt: decodes.py <trace> <window.json>"""
import collections, json, re, sys
begin, end = json.load(open(sys.argv[2]))
lines = [(float(l.split(' ', 1)[0]), l.split(' ', 1)[1].rstrip()) for l in open(sys.argv[1], errors='replace') if re.match(r'\d+\.\d+ ', l)]
mine = [(round(t - begin, 3), x) for t, x in lines if begin <= t <= end]
print('TRACE lines', len(lines), 'in the scene', len(mine))
kinds = collections.Counter(re.sub(r'\b[0-9a-f]{8,}\b', 'W', ' '.join(x.split()[:2])) for _, x in mine)
print('TRACE kinds', dict(kinds.most_common(20)))
lost, all_ = collections.Counter(), collections.Counter()
for _, x in mine:
    m = re.match(r'COMMIT (\S+) (.*?) prior=(\w+) image (.*) -> (.*)$', x)
    if m:
        who = re.sub(r'\d+\)|Some\(\d+\)', 'n', m[2]) + ' prior=' + m[3]
        all_[who] += 1
        if 'image Some' in m[4] and 'image Some' not in m[5]:
            lost[who] += 1
print('TRACE commits', dict(all_.most_common()))
print('TRACE commits that lost an image', dict(lost))
print('TRACE rows ms', [int(re.search(r'(\d+) ms', x)[1]) for _, x in mine if x.startswith('DECODED rows')])
print('TRACE all ms', [int(re.search(r'(\d+) ms', x)[1]) for _, x in mine if x.startswith('DECODED all')])
for t, x in mine:
    if 14 <= t <= 24:
        print('TRACE', t, x[:330])
