"""Supplementary reader, request, fairness, scope and runner checks."""
import json
import os
from pathlib import Path
import shutil
import time
import traceback
import sys
from probe import Scene, SOURCE, NODE


def run(variant, mode, runner='nodeTest'):
    scope = 'repository' if mode == 'repository' else 'user'
    scene = Scene('head' if variant == 'stable' else variant, 3, 1, mixed=False,
                  scope=scope, trigger='manual' if mode == 'manual' else 'edit')
    s = scene
    for root in s.roots:
        policy = json.loads((root/'squeal.config.json').read_text())
        policy['runner']['timeoutMs'] = 30000
        (root/'squeal.config.json').write_text(json.dumps(policy))
    row = {'variant': variant, 'mode': mode, 'runner': runner}
    try:
        if variant == 'stable':
            s.native = s.stable
            s.cmds = {r: s.stable for r in s.roots}
        if runner != 'nodeTest':
            for root in s.roots:
                config = json.loads((root / 'squeal.config.json').read_text())
                config.pop('nodeTest')
                config['checks'][0]['runner'] = runner
                if runner == 'vitest':
                    config['vitest'] = {}
                    shutil.rmtree(root / 'node_modules')
                    (root / 'node_modules').symlink_to(SOURCE / 'node_modules', target_is_directory=True)
                    text = (root / 'x.test.mjs').read_text().replace("import test from 'node:test';", "import {test} from 'vitest';")
                    (root / 'x.test.mjs').write_text(text)
                    (root / 'package.json').write_text('{"type":"module","devDependencies":{"vitest":"5.0.3"}}')
                elif runner == 'jest':
                    config['jest'] = [{'name': 'app', 'cwd': '.', 'config': 'jest.config.cjs', 'slow': True}]
                    (root / 'jest.config.cjs').write_text("module.exports={testMatch:['**/x.test.cjs'],maxWorkers:1};")
                    config['checks'] = []
                    config['slow'] = {'maxParallel': 1, 'include': ['**/*.test.cjs']}
                    shutil.rmtree(root / 'node_modules')
                    (root / 'node_modules').symlink_to(SOURCE / '.probe-jest/node_modules', target_is_directory=True)
                    text = (root / 'x.test.mjs').read_text()
                    text = text.replace("import test from 'node:test';", '')
                    text = text.replace("import { appendFileSync, existsSync } from 'node:fs';", "const {appendFileSync,existsSync}=require('node:fs');")
                    text = text.replace("import { setTimeout } from 'node:timers/promises';", "const {setTimeout}=require('node:timers/promises');")
                    (root / 'x.test.cjs').write_text(text)
                    (root / 'x.test.mjs').unlink()
                    (root / 'package.json').write_text('{"devDependencies":{"jest":"30.5.2"}}')
                else:
                    config['pytest'] = [{'name': 'app', 'cwd': '.', 'python': str(SOURCE / '.probe-python/bin/python'), 'include': ['test_x.py']}]
                    config['checks'][0]['tests'] = ['test_x.py']
                    (root / 'x.test.mjs').unlink()
                    text = f'''import json, os, time
from pathlib import Path
gate = Path({str(s.gate)!r})
def emit(kind):
    with (gate/'events').open('a') as f:
        f.write(json.dumps(dict(kind=kind,root={root.name!r},version=0,pid=os.getpid(),at=int(time.time()*1000)))+'\\n')
def test_one_slot():
    emit('start')
    by=time.monotonic()+20
    while not (gate/{('go-'+root.name)!r}).exists():
        assert time.monotonic()<by
        time.sleep(.01)
    time.sleep(.18)
    emit('end')
'''
                    (root / 'test_x.py').write_text(text)
                (root / 'squeal.config.json').write_text(json.dumps(config))
        first = s.roots[0]
        peer = s.roots[2] if mode == 'repository' else s.roots[1]
        args = ('run', '--all', '--force', '--wait', '60000') if mode == 'all' else ('run', '--slow', '--wait', '60000') if runner == 'jest' else ('start',)
        if mode == 'manual':
            for r in [first, peer]:
                s.submit(r, 'start')
            s.until(lambda: bool(s.starts()), seconds=2)
            row['starts_before_request'] = len(s.starts())
            args = ('run', 'browser', '--wait', '60000')
        if runner == 'jest':
            row['starts']=[s.cli(root,'start') for root in [first,peer]]
        s.submit(first, *args)
        if not s.until(lambda: bool(s.starts(first)), seconds=35):
            raise RuntimeError('first test never starts')
        s.submit(peer, *args)
        s.until(lambda: bool(s.starts(peer)), seconds=1.5)
        row['started_while_held'] = bool(s.starts(peer))
        if mode == 'status':
            row['waiting_json'] = s.cli(peer, 'status', '--json')
            row['waiting_text'] = s.cli(peer, 'status')
            import sqlite3
            with sqlite3.connect(peer/'.git/squeal/store.sqlite') as db:
                row['db_keys_before_ps'] = db.execute('select worktree_id,project,path,key,pending from test_file_keys').fetchall()
                row['db_slots_before_ps'] = db.execute("select key,value from meta where key like '%tier:%'").fetchall()
            row['ps'] = s.cli(peer, 'ps', '--repo', '--full')
            row['ps_json'] = s.cli(peer, 'ps', '--repo', '--json')
            import sqlite3
            dbpath=peer/'.git/squeal/store.sqlite'
            with sqlite3.connect(dbpath) as db:
                row['db_keys'] = db.execute('select worktree_id,project,path,key,pending from test_file_keys').fetchall()
                row['db_slots'] = db.execute("select key,value from meta where key like '%tier:%'").fetchall()
            row['wait_while_held'] = s.cli(peer, 'status', '--wait', '200', 'x.test.mjs', '--json')
        if mode == 'fair':
            s.submit(s.roots[2], 'start')
            s.release()
            deadline = time.monotonic() + 40
            changes = 0
            while time.monotonic() < deadline and not s.starts(s.roots[2]):
                for root in [first, peer]:
                    s.write(root, changes + 1)
                    changes += 1
                s.until(lambda: bool(s.starts(s.roots[2])), seconds=.3)
            row['alternating_edits'] = changes
            row['last_waiter_started'] = bool(s.starts(s.roots[2]))
        s.release()
        row['complete'] = s.until(lambda: bool(s.starts(peer)) and not s.active, seconds=100)
        if mode == 'status':
            row['wait_after_release'] = s.cli(peer, 'status', '--wait', '20000', 'x.test.mjs', '--json')
        row['events'] = s.events
        row['overlaps'] = s.overlaps
        row['longest_wait_ms'] = max((e['at'] - s.requested[e['root']] for e in s.starts()), default=0)
    except Exception:
        row['probe_error'] = traceback.format_exc()
        row['setup'] = s.cli(s.roots[0], 'setup', '--check', '--json')
        row['status_error'] = s.cli(s.roots[0], 'status', '--full', '--json')
        row['start_outputs'] = [dict(root=r.name,args=args,result=f.result()) for r,args,f in s.futures if f.done()]
    finally:
        s.close()
        row['command_errors'] = s.errors
    return row


out = Path('logs/more.jsonl')
out.parent.mkdir(exist_ok=True)
for variant in (['head'] if '--ps-only' in sys.argv else ['head', 'base', 'stable']):
    for mode in ([] if '--jest-only' in sys.argv else ['status'] if ('--runners-only' in sys.argv or '--ps-only' in sys.argv) else ['status', 'all', 'manual', 'repository', 'fair']):
        row = run(variant, mode)
        text = json.dumps(row)
        with out.open('a') as f:
            f.write(text + '\n')
        print(text, flush=True)
    for runner in ([] if '--ps-only' in sys.argv else ['jest'] if '--jest-only' in sys.argv else ['vitest', 'jest', 'pytest']):
        row = run(variant, 'runner', runner)
        text = json.dumps(row)
        with out.open('a') as f:
            f.write(text + '\n')
        print(text, flush=True)
