"""Changing a private linked install, with no writes to the workflow install."""
import json
import os
from pathlib import Path
import re
import time
import traceback

from probe import Fixture, OUT, PHASE, ROWS, W, parsed, save, stale_pass


def install(folder, version):
    package = folder / 'review-dep'
    package.mkdir(exist_ok=True)
    (package / 'index.js').write_text(f'export default {version};\n')
    (package / 'package.json').write_text(json.dumps(dict(name='review-dep', version=f'{version}.0.0', type='module', main='index.js')))
    (folder / '.package-lock.json').write_text(json.dumps(dict(packages={'node_modules/review-dep': {'version': f'{version}.0.0'}})))


def setup(side):
    f = Fixture(side)
    shared = f.dir / 'private-install'
    shared.mkdir()
    for child in (W / 'node_modules').iterdir():
        if child.name not in ['.package-lock.json', 'review-dep']:
            (shared / child.name).symlink_to(child, target_is_directory=child.is_dir())
    install(shared, 1)
    (f.root / 'node_modules').unlink()
    (f.root / 'node_modules').symlink_to(shared, target_is_directory=True)
    manifest = json.loads((f.root / 'package.json').read_text())
    manifest.setdefault('dependencies', {})['review-dep'] = '1.0.0'
    (f.root / 'package.json').write_text(json.dumps(manifest))
    for n in range(5):
        p = f.root / f'tests/t{n:02d}.test.mjs'
        body = p.read_text()
        body = "import dep from'review-dep';" + body
        body = body.replace(",value,token};", ",value:value+dep-1,token};")
        body = body.replace('assert.equal(value,0)', 'assert.equal(value+dep-1,0)')
        body = body.replace('expect(value).toBe(0)', 'expect(value+dep-1).toBe(0)')
        p.write_text(body)
    f.git('add', 'tests', 'package.json')
    f.git('commit', '-qm', 'read linked package at module initialization')
    return f, shared


fixtures = []
try:
    fixtures = [setup(side) for side in ['base', 'head', 'stable']]
    for mode in ['stopped', 'live']:
        for n in range(2 if PHASE == 'packages-pilot' else 6):
            for f, shared in fixtures:
                began = len(f.calls)
                try:
                    install(shared, 1)
                    f.seed()
                    if mode == 'stopped':
                        f.stop()
                    install(shared, 2 + n)
                    changed = dict(index=(shared / 'review-dep/index.js').read_text(),
                                   lock=(shared / '.package-lock.json').read_text())
                    start = f.cli('start') if mode == 'stopped' else None
                    statuses = [f.cli('status') for _ in range(3)]
                    before_named = []
                    if mode == 'live':
                        began_observing = time.monotonic()
                        for target in [.1, .5, 2]:
                            time.sleep(max(0, target - (time.monotonic() - began_observing)))
                            observed = f.cli('status', '--json')
                            before_named.append(dict(at=time.monotonic()-began_observing, call=observed, wrong=stale_pass(observed)))
                    named = f.cli('status', 'tests/t00.test.mjs', '--json')
                    snapshot = f.snapshot()
                    counter = f.counts()
                    plain = f.plain()
                    package_unchanged = changed == dict(index=(shared / 'review-dep/index.js').read_text(), lock=(shared / '.package-lock.json').read_text())
                    time.sleep(.2)
                    settled = f.cli('status', '--json')
                    wrong = ([stale_pass(start)] if start else []) + [stale_pass(r) for r in statuses + [named]]
                    save(dict(type='package-edit', side=f.side, mode=mode, round=n,
                              calls=f.calls[began:], start=start, statuses=statuses, named=named,
                              changed=changed, before_named=before_named, snapshot=snapshot, executions_before_plain=counter,
                              plain=plain, oracle_ok=plain['valid'] and len(plain['failed']) == 5 and package_unchanged,
                              wrong_current=wrong, settled=settled, settled_wrong=stale_pass(settled)))
                except Exception as e:
                    save(dict(type='error', side=f.side, mode=mode, round=n,
                              error=str(e), error_trace=traceback.format_exc(), calls=f.calls[began:]))
finally:
    for f, _ in fixtures:
        f.close()
rows = [r for r in ROWS if r['type'] == 'package-edit']
errors = [r for r in ROWS if r['type'] == 'error']
expected = 3 * 2 * (2 if PHASE == 'packages-pilot' else 6)
head_wrong = [r for r in rows if r['side'] == 'head' and (any(r['wrong_current']) or r['settled_wrong'])]
base_wrong = [r for r in rows if r['side'] == 'base' and (any(r['wrong_current']) or r['settled_wrong'])]
head_only = [r for r in head_wrong if not any(b['mode'] == r['mode'] and b['round'] == r['round'] for b in base_wrong)]
summary = dict(type='package-comparison', expected=expected, observed=len(rows), errors=len(errors),
               head_wrong=len(head_wrong), base_wrong=len(base_wrong), head_only=len(head_only), bad_oracles=sum(not r['oracle_ok'] for r in rows))
summary['match'] = len(rows) == expected and not errors and not head_only and not summary['bad_oracles']
save(summary)
(OUT / 'summary.json').write_text(json.dumps(summary, indent=2))
raise SystemExit(0 if summary['match'] else 1)
