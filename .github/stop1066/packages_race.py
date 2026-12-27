#!/usr/bin/env python3
"""Install records racing an edit, its keys, and a 300 ms test (row 1070)."""
import hashlib, json, os, shutil, sqlite3, subprocess as sp, threading, time, traceback
from pathlib import Path
from packages import PackageCase, ROOT, NODE, VERSIONS, run

RUNNER = os.environ.get('PROBE_RUNNER', 'node')
LAYOUT = os.environ.get('PACKAGE_LAYOUT', 'linked')
DELAY = int(os.environ.get('INSTALL_DELAY_MS', '100'))
ROUNDS = int(os.environ.get('ROUNDS', '1'))
LOCK = os.environ.get('PROJECT_LOCK', 'true') == 'true'
OUT = ROOT / 'evidence'
OUT.mkdir(exist_ok=True)

def ms():
    return time.time_ns() // 1_000_000

def prepare(p):
    # Preserve pnpm's relative symlinks in a private tree for each version.
    if RUNNER == 'vitest':
        sp.run(['cp', '-a', str(ROOT / 'node_modules') + '/.', str(p.install)], check=True)
    if LAYOUT != 'linked':
        (p.root / 'node_modules').unlink()
        p.install.rename(p.root / 'node_modules')
        p.install = p.root / 'node_modules'
    if LAYOUT == 'linked-package':
        target = p.home / 'external-pkg'
        (p.install / 'pkg').rename(target)
        (p.install / 'pkg').symlink_to(target)
    if LAYOUT not in ('linked', 'linked-package', 'ordinary'):
        raise ValueError(LAYOUT)
    p.package('1', 'one')
    config = json.loads((p.root / 'squeal.config.json').read_text())
    if RUNNER == 'vitest':
        config.pop('nodeTest')
        config['vitest'] = {}
        p.put('vitest.config.mjs', "export default{test:{include:['tests/*.test.mjs']}};\n")
    p.put('squeal.config.json', json.dumps(config))
    p.put('trigger.mjs', 'export const trigger=1;\n')
    load = "import test from 'node:test';" if RUNNER == 'node' else "import{test}from'vitest';"
    p.put('tests/pkg.test.mjs', load + """import{value}from'pkg';import{trigger}from'../trigger.mjs';import fs from'node:fs';
const log=(phase)=>fs.appendFileSync(process.env.PROBE_DIR+'/attempts.jsonl',JSON.stringify({phase,value,trigger,at:Date.now()})+'\\n');
test('pkg',async()=>{log('begin');await new Promise(r=>setTimeout(r,300));log('end');if(value!=='one')throw Error('wrong value '+value)});
""")
    result = run(['git','add','-A'], p.root, p.env)
    if result['exit']: raise RuntimeError(result)
    result = run(['git','commit','-qm','race fixture'], p.root, p.env)
    if result['exit']: raise RuntimeError(result)

def snapshot(p):
    db = p.root / '.git/squeal/store.sqlite'
    with sqlite3.connect(f'file:{db}?mode=ro', uri=True) as c:
        c.row_factory = sqlite3.Row
        c.execute('BEGIN')
        return {'known': p.sql(),
                'keys': [dict(r) for r in c.execute("select path,key,revision,pending from test_file_keys")],
                'runs': [dict(r) for r in c.execute("select id,started_at,ended_at,end_state,test_files from runs")]}

def install(p, times):
    try:
        times['begin'] = ms()
        p.package('2', 'two')
        # npm changes both the project lock and its hidden installed record.
        if LOCK:
            lock = p.root / 'package-lock.json'
            lock.write_text(lock.read_text().replace('1.0.0', '2.0.0'))
        times['end'] = ms()
    except Exception:
        times['error'] = traceback.format_exc()

def trace(p):
    path = p.home / 'trace/attempts.jsonl'
    return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []

def plain(p):
    args = [NODE, '--test', 'tests/pkg.test.mjs'] if RUNNER == 'node' else [NODE, p.root / 'node_modules/vitest/vitest.mjs', 'run', 'tests/pkg.test.mjs']
    return run(args, p.root, p.env, timeout=60)

def one(version, round_no):
    row = {'version': version, 'round': round_no, 'runner': RUNNER, 'layout': LAYOUT, 'delay_ms': DELAY, 'lock': LOCK}
    p = None
    timer = None
    try:
        p = PackageCase(version, f'race-{LAYOUT}-{DELAY}')
        row['binary_sha'] = p.binary_sha
        prepare(p)
        started = p.cli('start')
        if started['exit']: raise RuntimeError(started)
        p.hook('session-start')
        prompt = {'session_id':p.session, 'cwd':str(p.root), 'hook_event_name':'UserPromptSubmit','prompt':'go'}
        row['prompt'] = run([*p.bin,'hook','claude-code','user-prompt-submit'],p.root,p.env,json.dumps(prompt),timeout=30)
        first = p.cli('run','--all','--force','--wait','60000')
        if first['exit']: raise RuntimeError(first)
        p.settle()
        row['before'] = snapshot(p)
        row['edit_begin'] = ms()
        p.put('trigger.mjs', 'export const trigger=2;\n')
        row['edit_end'] = ms()
        times = {}
        timer = threading.Timer(DELAY / 1000, install, (p, times))
        timer.start()
        payload = {'session_id':p.session,'cwd':str(p.root),'hook_event_name':'PostToolBatch','tool_calls':[{'tool_name':'Edit'}]}
        row['tool'] = run([*p.bin,'hook','claude-code','post-tool-batch'],p.root,p.env,json.dumps(payload),timeout=30)
        points = {}
        for seconds in (1, 5, 30):
            target = row['edit_end'] + seconds * 1000
            while ms() < target: time.sleep(min(.05, (target - ms()) / 1000))
            points[str(seconds)] = snapshot(p)
        timer.join(5)
        row['install'] = times
        row['stored'] = points
        row['attempts_before_plain'] = trace(p)
        row['plain'] = plain(p)
        current = [r for r in points['30']['known'] if r['validity'] == 'current']
        row['unconfirmed_at_30'] = not bool(current)
        row['wrong'] = bool(current) and ((current[0]['outcome'] == 'pass') != (row['plain']['exit'] == 0))
        if times.get('error'): row['error'] = times['error']
    except Exception:
        row['error'] = traceback.format_exc()
    finally:
        if timer: timer.join(5)
        if p: p.close()
    return row

def main():
    rows = []
    with (OUT / 'packages-race.jsonl').open('a') as f:
        for n in range(1, ROUNDS + 1):
            for version in VERSIONS:
                row = one(version,n); rows.append(row)
                f.write(json.dumps(row) + '\n'); f.flush()
                print('ROW',json.dumps({k:row.get(k) for k in ('version','round','runner','layout','delay_ms','lock','wrong','unconfirmed_at_30','error','edit_end','install')}),flush=True)
    for version in VERSIONS:
        mine = [r for r in rows if r['version'] == version]
        print('SUM', version, 'lock', LOCK, 'rows',len(mine),'errors',sum('error' in r for r in mine),
              'wrong',sum(bool(r.get('wrong')) for r in mine),
              'unconfirmed_at_30',sum(bool(r.get('unconfirmed_at_30')) for r in mine),flush=True)
    if any('error' in r for r in rows): raise SystemExit(1)

if __name__ == '__main__': main()
