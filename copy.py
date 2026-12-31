"""PROBE ONLY: a test copies a tracked folder and reads the copy. Then a file in the tracked folder changes.
copy.py <label> <package> <node folder>"""
import json, os, shutil, subprocess as sp, sys, time
from pathlib import Path
label, package, node = sys.argv[1], Path(sys.argv[2]).resolve(), sys.argv[3]
B = Path('/home/runner/w'); H, P, RAN = B / 'home', B / 'p', B / 'ran.log'
for d in (H / '.config/squeal', B / 'tmp', B / 'run', P): d.mkdir(parents=True)
(B / 'run').chmod(0o700); RAN.write_text('')
env = dict(HOME=str(H), PATH=f'{node}:/usr/bin:/bin', TMPDIR=str(B / 'tmp'), XDG_RUNTIME_DIR=str(B / 'run'), LANG='C.UTF-8', GIT_CONFIG_NOSYSTEM='1',
           **{f'GIT_{a}_{b}': 'x@example.org' for a in ('AUTHOR', 'COMMITTER') for b in ('NAME', 'EMAIL')})
def run(*a, wait=200, show=0):
    p = sp.run([str(x) for x in a], cwd=P, env=env, capture_output=True, text=True, timeout=wait)
    if show: print('$', *a[-4:], '->', p.returncode, (p.stdout + p.stderr)[-show:], flush=True)
    return p
def put(name, text): (P / name).parent.mkdir(parents=True, exist_ok=True); (P / name).write_text(text)
SQ = package / 'bin/squeal'
COPY = {  # what the test copies, and what it reads: only the copy
    'tmp': "const d=fs.mkdtempSync(path.join(os.tmpdir(),'c-'));fs.cpSync('fixtures/x',d+'/x',{recursive:true});",
    'in': "fs.mkdirSync('.tmp',{recursive:true});const d=fs.mkdtempSync('.tmp/c-');fs.cpSync('fixtures/x',d+'/x',{recursive:true});",
    'file': "const d=fs.mkdtempSync(path.join(os.tmpdir(),'c-'));fs.mkdirSync(d+'/x');fs.cpSync('fixtures/x/a.txt',d+'/x/a.txt');",
    'read': "const d='fixtures';",
    'none': "const d=fs.mkdtempSync(path.join(os.tmpdir(),'c-'));fs.mkdirSync(d+'/x');fs.writeFileSync(d+'/x/a.txt','good');"}
for kind, head in (('v', "import {test} from 'vitest';"), ('n', "import {test} from 'node:test';")):
    for name, copy in COPY.items():
        put(f'test/{kind}/{name}.test.mjs', head + "import fs from 'node:fs';import os from 'node:os';import path from 'node:path';\ntest('copy',()=>{" + copy +
            "try{const all=(d==='fixtures'?['a.txt']:fs.readdirSync(d+'/x')).map((f)=>fs.readFileSync(d+'/x/'+f,'utf8').trim());" + f"fs.appendFileSync('{RAN}','{kind}-{name} '+all.join(',')+'\\n');" +
            "if(all.includes('BAD'))throw new Error('BAD copy');}finally{if(d!=='fixtures')fs.rmSync(d,{recursive:true})}});\n")
put('fixtures/x/a.txt', 'good\n'); put('fixtures/x/b.txt', 'good\n'); put('other/note.txt', 'good\n'); put('.gitignore', 'node_modules\n.tmp\n')
put('package.json', json.dumps(dict(name='p', private=True, type='module', devDependencies=dict(vitest='5.0.3'))))
put('vitest.config.mjs', "export default {test:{include:['test/v/*.test.mjs']}};\n")
put('squeal.config.json', json.dumps(dict(nodeTest=[dict(name='unit', include=['test/n/*.test.mjs'])])))
keep = env['PATH']; env['PATH'] = os.environ['NOW'] + ':' + keep
got = run(os.environ['NOW'] + '/npm', 'install', '--no-audit', '--no-fund', show=900); env['PATH'] = keep
if got.returncode: raise SystemExit('no packages')
print('node of the project', run('node', '--version').stdout); run('git', 'init', '-q', '-b', 'main'); run('git', 'add', '-A'); run('git', 'commit', '-qm', 'x'); time.sleep(3)
TESTS = [f'test/{k}/{n}.test.mjs' for k in 'vn' for n in COPY]
def ran(): return [l.split(' ')[0] for l in RAN.read_text().splitlines()]
def quiet(least=25, still=12, most=100):
    began = last = time.time(); n = len(ran())
    run(SQ, 'status', '--wait', '20000')
    while time.time() - began < most:
        if len(ran()) != n: n, last = len(ran()), time.time()
        if time.time() - began > least and time.time() - last > still: return
        time.sleep(1)
def verdicts():
    out = {}
    for t in TESTS:
        p = run(SQ, 'status', t, '--json')
        try: s = json.loads(p.stdout)['selection']; f = [x for x in s['testFiles'] if t in json.dumps(x)]; out[t] = f[0].get('verdict', f[0].get('state', f[0])) if f else 'not listed'
        except Exception as e: out[t] = f'exit {p.returncode} {type(e).__name__}'
    return out
run(SQ, 'start', show=400); time.sleep(8)
run(SQ, 'run', '--all', '--wait', show=700); quiet()
base = verdicts(); print('after the first full run', sorted(ran()), json.dumps(base), flush=True)
print(run(SQ, 'status', TESTS[0], '--json').stdout[-1500:])
rows = []
def step(name, do, undo):
    before = len(ran()); do(); quiet(); auto = ran()[before:]; said = verdicts(); mid = len(ran())
    run(SQ, 'run', '--all', '--wait', show=300); quiet(8, 6); asked = ran()[mid:]; after = verdicts()
    direct = {}
    for t in TESTS:
        k, n = t.split('/')[1], t.split('/')[2].split('.')[0]
        direct[t] = run(node + '/node', '--test', t).returncode if k == 'n' else run(node + '/node', 'node_modules/vitest/vitest.mjs', 'run', t).returncode
    for t in TESTS:
        i = f"{t.split('/')[1]}-{t.split('/')[2].split('.')[0]}"
        rows.append((label, os.path.basename(os.path.dirname(os.path.dirname(node))), name, i, f'ran {auto.count(i)}x', said[t], f'full run: ran {asked.count(i)}x', after[t], 'truth ' + ('pass' if direct[t] == 0 else 'fail')))
        print('ROW', *rows[-1], sep=' | ', flush=True)
    undo(); quiet()
def text(f, a): return lambda: (P / f).write_text(a)
step('edit', text('fixtures/x/a.txt', 'BAD\n'), text('fixtures/x/a.txt', 'good\n'))
step('add', text('fixtures/x/c.txt', 'BAD\n'), lambda: (P / 'fixtures/x/c.txt').unlink())
step('unrelated', text('other/note.txt', 'other\n'), text('other/note.txt', 'good\n'))
run(SQ, 'stop', show=200)
