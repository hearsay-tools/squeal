"""Runs the files behind a "no other failure" FAIL without Squeal, so that a flaky test of the repository can be told from a fault."""
from scenario import *
RUNS = 8; FILES = 3

def alone():
    """Recorded only: the verdict stays."""
    for (w, path), names in list(suspects.items())[:FILES]:
        try:
            result, detail = 'MEASURED', runs(w, path)
        except Exception as e:
            result, detail = 'ERROR', f'{type(e).__name__}: {str(e)[:300]}'
        record(f'{path} without Squeal', result, 0, f'{detail}; failed under Squeal: {sorted(names)}', required=False)
    if len(suspects) > FILES:
        log(len(suspects) - FILES, 'more files were not run without Squeal')

def runs(w, path):
    top = next(d for d in (w / path).parents if list(d.glob('vite*.config.*')) or d == w)
    if top == w:
        return 'not run: no Vitest settings beside it'
    failed = collections.Counter(); bad = 0; out = EV / 'alone.json'
    for _ in range(RUNS):
        out.unlink(missing_ok=True)
        p = run(top, 'timeout', '120', 'node', w / 'node_modules/vitest/vitest.mjs', 'run', (w / path).relative_to(top),
                '--reporter=json', f'--outputFile={out}', expect=None)
        bad += p.returncode != 0
        if out.is_file():
            failed.update(t['fullName'].strip() for f in json.loads(out.read_text())['testResults'] for t in f['assertionResults'] if t['status'] == 'failed')
    return f'{bad} of {RUNS} runs failed, by test {dict(failed)}'
