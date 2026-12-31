"""prep.py <results.json.gz> <checkout> <out.json>: file lists of a published bundle as input of the bench."""
import collections, gzip, hashlib, json, os, re, sys
b = json.load(gzip.open(sys.argv[1])); root = sys.argv[2]
SPEC = re.compile(r'''(?:from|import)\s*\(?\s*["'](\.[^"']+)["']''')
BARE = re.compile(r'''from\s*["']((?:node:)?[@a-z][^"']*)["']''')
BUILT = set('assert async_hooks buffer child_process cluster crypto dns events fs http https module net os path perf_hooks process readline stream string_decoder timers tls tty url util v8 vm worker_threads zlib inspector'.split())
known = {p for f in b['testFiles'] for p in (f['closure'] or {}).get('paths', [])}
rows = {}
def row(p):
    if p in rows: return
    try: data = open(os.path.join(root, p), 'rb').read()
    except OSError: rows[p] = None; return
    static, dynamic = [], []
    for m in SPEC.finditer(data.decode(errors='replace')):
        t = os.path.normpath(os.path.join(os.path.dirname(p), m[1])).replace('.js', '.ts')
        if t in known: (dynamic if 'import(' in m[0] else static).append(t)
    bare, built = set(), set()
    for m in BARE.finditer(data.decode(errors='replace')):
        n = m[1]
        if n.startswith('node:'): built.add(n[5:].split('/')[0])
        elif n.split('/')[0] in BUILT: built.add(n.split('/')[0])
        else: bare.add('/'.join(n.split('/')[:2 if n[0] == '@' else 1]))
    rows[p] = [hashlib.sha1(data).hexdigest(), static, dynamic, sorted(bare), sorted(built)]
files = []
for f in b['testFiles']:
    c, o = f['closure'], f['observed'] or {}
    if not c or not os.path.exists(os.path.join(root, f['path'])): continue
    seen = o.get('observed', []); mods = o.get('observedModules', []); direct = o.get('observedDirect', [])
    extra = set(seen)
    walk = [p for p in c['paths'] if p not in extra or p in set(mods)]
    graph = []
    for p in walk:
        if p.endswith(('.ts', '.mjs', '.js', '.cjs')) :
            row(p)
            if rows[p]: graph.append(p)
    files.append(dict(project=f['project'], path=f['path'], walk=walk, graph=graph,
        report=dict(testFile=dict(project=f['project'], path=f['path']), paths=[p for p in seen if not p.endswith('/')],
                    modules=mods, direct=direct, directories=[p[:-1] if p != './' else '' for p in seen if p.endswith('/')])))
envs = [dict(project=e['project'], config=json.dumps(e['descriptor']['config']), files=[x[0] if isinstance(x, list) else x.get('path') for x in e['descriptor'].get('files', [])]) for e in b['environments']]
json.dump(dict(rows={k: v for k, v in rows.items() if v}, files=files, environments=envs), open(sys.argv[3], 'w'))
print(len(files), sum(len(f['walk']) for f in files), sum(len(f['graph']) for f in files), len(rows), [e['files'] for e in envs])
