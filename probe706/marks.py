"""PROBE BRANCH ONLY (032-1413). marks.py <marks files>: what each scene cost, from the whole process."""
import json
import sys

for f in sys.argv[1:]:
    print('==', f.split('/')[-1])
    scenes = {}
    for l in open(f):
        m = json.loads(l)
        scenes.setdefault(m['scene'], []).append(m)
    for scene, ms in scenes.items():
        a = ms[0]
        zero = {'whole': 0, 'children': 0, 'threads': {}, 'pid': None, 'io': {}}
        for m in ms[1:]:
            s, z = m['spent'] or zero, a['spent'] or zero
            if s['pid'] != z['pid'] and z['pid']:
                z = zero
            d = {k: v - z['threads'].get(k, 0) for k, v in s['threads'].items()}
            engines = sum(v for k, v in d.items() if k.startswith('engine-'))
            top = ', '.join(f'{k} {v:.1f}' for k, v in sorted(d.items(), key=lambda x: -x[1])[:8])
            whole = s['whole'] - z['whole']
            io = {k: (s['io'].get(k, 0) - z['io'].get(k, 0)) / 1e6 for k in ('syscr', 'rchar', 'syscw', 'wchar')}
            print(f"  reads {io['syscr']:.3f} M of {io['rchar']:.0f} MB, writes {io['syscw']:.3f} M of {io['wchar']:.0f} MB")
            every = s.get('all', 0) - z.get('all', 0)
            print(f"{scene} {m['what']:10} {m['at'] - a['at']:6.1f} s | ALL {every:6.1f} = daemon {whole:6.1f} + rest {every - whole:6.1f} | processes {s.get('processes')}, children {s['children'] - z['children']:6.1f}"
                  f" | engines alive {engines:5.1f}, all threads alive {sum(d.values()):6.1f} | {top}")
