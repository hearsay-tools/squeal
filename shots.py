"""PROBE ONLY (032-1318): a test writes a file of its own into a folder of the project that Git ignores and that was there before.
shots.py <label> <package> <here|there>"""
import contextlib, json, os, shutil, sqlite3, subprocess as sp, sys, time
from pathlib import Path
label, package, place = sys.argv[1], Path(sys.argv[2]).resolve(), sys.argv[3]
node = os.path.dirname(shutil.which('node')); pnpm = os.path.dirname(shutil.which('pnpm'))
B = Path('/home/runner/w'); H, P, RAN = B / 'home', B / 'p', B / 'ran.log'
for d in (H / '.config/squeal', H / 'there', B / 'tmp', B / 'run', P): d.mkdir(parents=True)
(B / 'run').chmod(0o700); RAN.write_text('')
env = dict(HOME=str(H), PATH=f'{H}:{node}:{pnpm}:/usr/bin:/bin', TMPDIR=str(B / 'tmp'), XDG_RUNTIME_DIR=str(B / 'run'), LANG='C.UTF-8', GIT_CONFIG_NOSYSTEM='1',
           **{f'GIT_{a}_{b}': 'x@example.org' for a in ('AUTHOR', 'COMMITTER') for b in ('NAME', 'EMAIL')})
def run(*a, wait=200, show=0):
    p = sp.run([str(x) for x in a], cwd=P, env=env, capture_output=True, text=True, timeout=wait)
    if show: print('$', *a[-4:], '->', p.returncode, (p.stdout + p.stderr)[-show:], flush=True)
    return p
def put(name, text): (P / name).parent.mkdir(parents=True, exist_ok=True); (P / name).write_text(text)
SQ = package / 'bin/squeal'
WRITE = {
    'own': "fs.writeFileSync(shot,'x');",
    'child': "execFileSync(process.execPath,['-e','require(\"fs\").writeFileSync(process.argv[1],\"x\")',shot]);",
    'shell': "execFileSync('sh',['-c','echo x > \"$0\"',shot]);",
    'server': "await (await fetch('http://127.0.0.1:'+process.env.SHOT_PORT+'/?'+encodeURIComponent(path.resolve(shot)))).text();"}
FOLDER = {  # what the test does with the folder before it writes
    'only': '', 'mkdir': "fs.mkdirSync(dir,{recursive:true});", 'look': "fs.mkdirSync(dir,{recursive:true});fs.existsSync(dir);",
    'list': "fs.readdirSync(dir);", 'read': "fs.readFileSync(dir+'/old.txt','utf8');fs.writeFileSync(dir+'/old.txt','again '+Date.now());", 'back': ''}
CASES = [(w, f) for w in WRITE for f in ('only', 'look', 'list')] + [('own', 'mkdir'), ('own', 'read'), ('own', 'back')]
names = []
for w, f in CASES:
    n = f'{w}-{f}'; names.append(n)
    after = "fs.readFileSync(shot);" if f == 'back' else ''
    put(f'test/{n}.test.mjs', f"""import {{ test, expect }} from 'vitest';
import fs from 'node:fs'; import path from 'node:path'; import {{ execFileSync }} from 'node:child_process';
import {{ broken }} from '../src/flag.mjs';
test('shot', async () => {{
  fs.appendFileSync('{RAN}', '{n}\\n');
  const dir = 'out/{n}'; {FOLDER[f]}
  const shot = dir + '/shot-' + Date.now() + '.png';
  await new Promise((r) => setTimeout(r, 1500));
  {WRITE[w]}{after}
  await new Promise((r) => setTimeout(r, 1500));
  expect(broken).toBe(false);
}}, 20000);
""")
    put(f'out/{n}/old.txt', 'old')
put('test/away.test.mjs', f"import {{ test, expect }} from 'vitest';import fs from 'node:fs';import os from 'node:os';import {{ broken }} from '../src/flag.mjs';\ntest('shot',()=>{{fs.appendFileSync('{RAN}','away\\n');fs.writeFileSync(os.tmpdir()+'/shot-'+Date.now(),'x');expect(broken).toBe(false)}});\n"); names.append('away')
put('setup.mjs', "import http from 'node:http';import fs from 'node:fs';\nexport default async function(){for(const n of NAMES)if(!fs.existsSync('out/'+n+'/old.txt')){fs.mkdirSync('out/'+n,{recursive:true});fs.writeFileSync('out/'+n+'/old.txt','old')}const s=http.createServer((q,r)=>{fs.writeFileSync(decodeURIComponent(q.url.slice(2)),'x');r.end('ok')});await new Promise((r)=>s.listen(0,'127.0.0.1',r));process.env.SHOT_PORT=String(s.address().port);return()=>new Promise((r)=>{s.closeAllConnections();s.close(r)})}\n".replace('NAMES', json.dumps(names)))
flag = lambda broken: put('src/flag.mjs', f'export const broken = {json.dumps(broken)};\n')
put('.gitignore', 'node_modules\nout\n'); put('squeal.config.json', '{}'); put('vitest.config.mjs', "export default {test:{include:['test/*.test.mjs'],globalSetup:['./setup.mjs']}};\n")
put('package.json', json.dumps(dict(name='p', private=True, type='module', packageManager=os.environ['PNPM'], devDependencies=dict(vitest='5.0.3'))))
if place == 'there':
    (H / 'ssh').write_text('#!/bin/sh\nset -eu\nHOME="${0%/*}/there"\nexport HOME\ncd "$HOME"\nfor cmd; do :; done\nexec sh -c "$cmd"\n'); (H / 'ssh').chmod(0o755)
    (H / '.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(P): dict(target='fake', runners=['vitest'], lanes='all', start='eager', planning='remote', environmentMode='remote-key', whenLost='not-run', diskCheck=dict(enabled=False))})))
broken = sys.argv[4] == 'fail'          # is the first run a failing one?
flag(broken)
if run('pnpm', 'install', '--no-frozen-lockfile', '--ignore-scripts', show=300).returncode: raise SystemExit('no packages')
run('git', 'init', '-q', '-b', 'main'); run('git', 'add', '-A'); run('git', 'commit', '-qm', 'x'); time.sleep(3)
ran = lambda: RAN.read_text().split()
def quiet(least=30, still=25, most=240):
    began = last = time.time(); n = len(ran())
    while time.time() - began < most:
        if len(ran()) != n: n, last = len(ran()), time.time()
        if time.time() - began > least and time.time() - last > still: return
        time.sleep(1)
    print('not quiet after', most)
def verdicts():
    s = json.loads(run(SQ, 'status', 'test', '--json').stdout)
    return {Path(x['path']).name.split('.')[0]: x.get('verdict', '?') for x in s['selection']['testFiles'] if 'path' in x} or {'raw': json.dumps(s)[:1500]}
def phase(name, truth):
    before = len(ran()); quiet(); got = ran()[before:]; said = verdicts()
    for n in names: print('ROW', label, place, sys.argv[4] + ' first', name, n, f'ran {got.count(n)}x', said.get(n, said.get('raw', 'not listed')), 'truth ' + truth, sep=' | ', flush=True)
    full = run(SQ, 'status', '--full').stdout
    print('\n'.join(l[:330] for l in full.splitlines() if 'in a row' in l or 'kept' in l)[:3500], flush=True)
run(SQ, 'start', show=300); time.sleep(10); run(SQ, 'run', '--all', '--wait', wait=300, show=300)
phase('1 first', 'fail' if broken else 'pass')
def touch(k): put('src/flag.mjs', f'export const broken = {json.dumps(k)}; // {time.time()}\n')
touch(broken); phase('2 again, inputs learned', 'fail' if broken else 'pass')
touch(True); phase('3 broken by an edit', 'fail')
before = len(ran()); time.sleep(60); print('IDLE', label, place, sys.argv[4], 'runs in 60 s without a change:', len(ran()) - before, flush=True)
touch(False); phase('4 repaired', 'pass')
# (a) broken, and repaired while those runs are on: nobody may tell the failure for the repaired code.
before = len(ran()); touch(True); end = time.time() + 60
while len(ran()) < before + 2 and time.time() < end: time.sleep(.1)
time.sleep(1); touch(False); at = time.time(); told = {}
while time.time() - at < 45:
    for n, v in verdicts().items():
        if v == 'fail': told.setdefault(n, round(time.time() - at, 1))
    time.sleep(2)
print('DURING', label, place, sys.argv[4], 'runs begun before the repair', len(ran()) - before, 'failures said after it (s):', json.dumps(told), flush=True)
phase('5 repaired during the runs', 'pass')
logs = list((P / '.git/squeal/logs').glob('*.log'))
for l in logs: print(l.name, l.read_text()[-1500:])
run(SQ, 'stop', show=100)
