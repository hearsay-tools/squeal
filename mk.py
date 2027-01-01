"""PROBE ONLY (032-1329): a test makes its own folder in the project by a promise, or Vitest does.
mk.py <label> <package> <here|there> <own|vitest>"""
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
VTMP = sys.argv[4] == 'vitest'    # Vitest's own temporary folder lies in the project
NAME = {
    'time': "Date.now()+'-'+Math.random().toString(36).slice(2)", 'nano': "Buffer.from(crypto.getRandomValues(new Uint8Array(12))).toString('hex')",
    'pid': "'p'+process.pid", 'uuid': "crypto.randomUUID()", 'fixed': "'fixed'"}
MAKE = {
    'sync': "fs.mkdirSync(dir,{recursive:true});", 'await': "await mkdir(dir,{recursive:true});",
    'flat': "fs.mkdirSync('fix/.tmp',{recursive:true});await mkdir(dir);", 'then': "await mkdir(dir,{recursive:true}).then(()=>1);",
    'deep': "await mkdir(dir+'/a/b',{recursive:true});"}
CASES = [('sync', 'time'), ('sync', 'fixed'), ('await', 'time'), ('await', 'nano'), ('await', 'pid'), ('await', 'uuid'), ('await', 'fixed'), ('flat', 'time'), ('then', 'time'), ('deep', 'time'), ('await', 'time', 'left')]
names = []
HEAD = """import { test, expect } from 'vitest';
import fs from 'node:fs'; import { mkdir, mkdtemp, writeFile, readFile, rm } from 'node:fs/promises';
import { broken } from '../src/flag.mjs';
"""
def case(n, make, end="await rm(dir,{recursive:true});"):
    names.append(n)
    put(f'test/{n}.test.mjs', HEAD + f"""test('own folder', async () => {{
  fs.appendFileSync('{RAN}', '{n}\\n');
  {make}
  await writeFile(dir+'/f','1');
  expect(await readFile(dir+'/f','utf8')).toBe('1');
  expect(fs.existsSync(dir+'/none')).toBe(false);
  await new Promise((r) => setTimeout(r, 300));
  {end}
  expect(broken).toBe(false);
}}, 20000);
""")
if not VTMP:
    for how, name, *left in CASES:
        case('-'.join([how, name, *left]), f"const dir='fix/.tmp/{how}-'+{NAME[name]};{MAKE[how]}", '' if left else "await rm(dir,{recursive:true});")
    case('mkdtemp', "fs.mkdirSync('fix/.tmp',{recursive:true});const dir=await mkdtemp('fix/.tmp/t-');")
OLDNAME = '.tmp/V1StGXR8_Z5jdHi6B-myT/ssr/f'
WRITTEN = VTMP and place == 'here'    # a test that reads a path in there that is written out in it
if WRITTEN:
    names.append('written-out'); put(OLDNAME, 'x')
    put('test/written-out.test.mjs', HEAD + f"test('reads it',()=>{{fs.appendFileSync('{RAN}','written-out\\n');expect(fs.readFileSync('{OLDNAME}','utf8')).toBe('x');expect(broken).toBe(false)}});\n")
for n in ('plain', 'plain2'):
    names.append(n); put(f'test/{n}.test.mjs', HEAD + f"test('plain',()=>{{fs.appendFileSync('{RAN}','{n}\\n');expect(broken).toBe(false)}});\n")
put('fix/kept.txt', 'kept')
flag = lambda broken: put('src/flag.mjs', f'export const broken = {json.dumps(broken)};\n')
put('.gitignore', 'node_modules\n.tmp\n'); put('squeal.config.json', '{}'); put('vitest.config.mjs', ("import fs from 'node:fs';import path from 'node:path';const t=path.resolve('.tmp');fs.mkdirSync(t,{recursive:true});process.env.TMPDIR=t;\n" if VTMP else '') + "export default {test:{include:['test/*.test.mjs']}};\n")
put('package.json', json.dumps(dict(name='p', private=True, type='module', packageManager=os.environ['PNPM'], devDependencies=dict(vitest='5.0.3'))))
if place == 'there':
    (H / 'ssh').write_text('#!/bin/sh\nset -eu\nHOME="${0%/*}/there"\nexport HOME\ncd "$HOME"\nfor cmd; do :; done\nexec sh -c "$cmd"\n'); (H / 'ssh').chmod(0o755)
    (H / '.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(P): dict(target='fake', runners=['vitest'], lanes='all', start='eager', planning='remote', environmentMode='remote-key', whenLost='not-run', diskCheck=dict(enabled=False))})))
broken = False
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
    for n in names: print('ROW', label, place, sys.argv[4], name, n, f'ran {got.count(n)}x', said.get(n, said.get('raw', 'not listed')), 'truth ' + truth, sep=' | ', flush=True)
    full = run(SQ, 'status', '--full').stdout
    print('\n'.join(l[:330] for l in full.splitlines() if 'in a row' in l or 'kept' in l)[:3500], flush=True)
run(SQ, 'start', show=300); time.sleep(10); run(SQ, 'run', '--all', '--wait', wait=300, show=300)
phase('1 first', 'pass')
def touch(k): put('src/flag.mjs', f'export const broken = {json.dumps(k)}; // {time.time()}\n')
for k, (what, broken) in enumerate([('edit', False), ('edit', False), ('broken', True), ('repaired', False)], 2):
    touch(broken); phase(f'{k} {what}', 'fail' if broken else 'pass')
if WRITTEN:
    put(OLDNAME, 'y'); phase('6 file there changed', 'pass, written-out fail')
    put(OLDNAME, 'x'); phase('7 file there back', 'pass')
before = len(ran()); time.sleep(60); print('IDLE', label, place, sys.argv[4], 'runs in 60 s without a change:', len(ran()) - before, flush=True)
if place == 'there': print('left there', sp.run('find . -path ./node_modules -prune -o -path "*/.tmp/*" -print | head -20', shell=True, cwd=str(H / 'there'), capture_output=True, text=True).stdout)
logs = list((P / '.git/squeal/logs').glob('*.log'))
for l in logs: print(l.name, l.read_text()[-1500:])
run(SQ, 'stop', show=100)
