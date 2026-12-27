"""A promised verdict is the first reader after a live install change."""
import json
import os
from pathlib import Path
import sys
import traceback

sys.path.insert(0, str(Path(__file__).parent / 'review1051'))
import probe
from probe import Fixture, OUT, ROWS, W, parsed, save


def install(folder, version):
    package = folder / 'review-wait-dep'
    package.mkdir(exist_ok=True)
    (package / 'index.js').write_text(f'export default {version};\n')
    (package / 'package.json').write_text(json.dumps(dict(name='review-wait-dep', version=f'{version}.0.0', type='module', main='index.js')))
    (folder / '.package-lock.json').write_text(json.dumps(dict(packages={'node_modules/review-wait-dep': {'version': f'{version}.0.0'}})))


def fixture(side, real):
    f = Fixture(side, regular=real)
    if real:
        shared = f.root / 'node_modules'
    else:
        shared = f.dir / 'private-install'
        shared.mkdir()
        for child in (W / 'node_modules').iterdir():
            if child.name not in ['.package-lock.json', 'review-wait-dep']:
                (shared / child.name).symlink_to(child, target_is_directory=child.is_dir())
        (f.root / 'node_modules').unlink()
        (f.root / 'node_modules').symlink_to(shared, target_is_directory=True)
    install(shared, 1)
    manifest = json.loads((f.root / 'package.json').read_text())
    manifest.setdefault('dependencies', {})['review-wait-dep'] = '1.0.0'
    (f.root / 'package.json').write_text(json.dumps(manifest))
    for n in range(5):
        path = f.root / f'tests/t{n:02d}.test.mjs'
        body = "import dep from'review-wait-dep';" + path.read_text()
        body = body.replace(',value,token};', ',value:value+dep-1,token};')
        body = body.replace('assert.equal(value,0)', 'assert.equal(value+dep-1,0)')
        body = body.replace('expect(value).toBe(0)', 'expect(value+dep-1).toBe(0)')
        path.write_text(body)
    f.git('add', 'tests', 'package.json')
    f.git('commit', '-qm', 'read package before callback')
    return f, shared


fixtures = []
try:
    for layout in ['symlink', 'real']:
        probe.VARIANT = layout
        fixtures = [fixture(side, layout == 'real') for side in ['base', 'head', 'stable']]
        for n in range(6):
            for f, shared in fixtures:
                began = len(f.calls)
                try:
                    install(shared, 1)
                    f.seed()
                    install(shared, n + 2)
                    before = (shared / 'review-wait-dep/index.js').read_bytes()
                    answer = f.cli('status', '--wait', '2000', 'tests/t00.test.mjs', '--json', timeout=10)
                    snap, counter = f.snapshot(), f.counts()
                    plain = f.plain()
                    entries = parsed(answer).get('selection', {}).get('testFiles', [])
                    wrong = answer['code'] == 0 or any(e.get('state') == 'current' and e.get('verdict') == 'pass' for e in entries)
                    save(dict(type='first-wait', side=f.side, round=n, calls=f.calls[began:], answer=answer,
                              snapshot=snap, executions_before_plain=counter, plain=plain, wrong_verdict=wrong,
                              oracle_ok=plain['valid'] and len(plain['failed']) == 5 and before == (shared / 'review-wait-dep/index.js').read_bytes()))
                except Exception as e:
                    save(dict(type='error', side=f.side, round=n, error=str(e), error_trace=traceback.format_exc()))
        for f, _ in fixtures:
            f.close()
except Exception as e:
    save(dict(type='error', error=str(e), error_trace=traceback.format_exc()))
finally:
    for f, _ in fixtures:
        f.close()
rows = [r for r in ROWS if r['type'] == 'first-wait']
errors = [r for r in ROWS if r['type'] == 'error']
summary = dict(type='wait-comparison', expected=36, observed=len(rows), errors=len(errors),
               head_wrong=sum(r['wrong_verdict'] for r in rows if r['side'] == 'head'),
               base_wrong=sum(r['wrong_verdict'] for r in rows if r['side'] == 'base'),
               stable_wrong=sum(r['wrong_verdict'] for r in rows if r['side'] == 'stable'),
               bad_oracles=sum(not r['oracle_ok'] for r in rows))
summary['match'] = len(rows) == 36 and not errors and not summary['head_wrong'] and not summary['bad_oracles']
save(summary)
(OUT / 'summary.json').write_text(json.dumps(summary, indent=2))
raise SystemExit(0 if summary['match'] else 1)
