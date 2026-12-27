"""Runs the files behind a "no other failure" FAIL without Squeal, so that a flaky test of the repository can be told from a fault."""
from scenario import *
RUNS = 8; FILES = 3

def alone():
    """Recorded only: the verdict stays."""
    for (w, path), names in list(suspects.items())[:FILES]:
        try:
            result, detail = 'MEASURED', compared(names, *runs(w, path))
        except Exception as e:
            result, detail = 'ERROR', f'{type(e).__name__}: {str(e)[:300]}'
        record(f'{path} without Squeal', result, 0, f'{detail}; failed under Squeal: {sorted(names)}', required=False)
    if len(suspects) > FILES:
        log(len(suspects) - FILES, 'more files were not run without Squeal')

def compared(names, bad, failed):
    """Says whether each test that failed under Squeal also fails by itself every time. A reader decides what follows."""
    flat = {k.replace(' > ', ' '): n for k, n in failed.items()}
    other = sorted(n for n in names if flat.get(n.replace(' > ', ' ')) != RUNS)
    same = f'NOT the same: {len(other)} of {len(names)} did not fail in every run: {other[:8]}' if other else f'the same {len(names)} failed in every run'
    return f'{bad} of {RUNS} runs failed; {same}; by test {dict(failed)}'

def runs(w, path):
    """How many runs failed, and how often each test did."""
    failed = collections.Counter(); bad = 0; out = EV / 'alone.json'
    native = 'node:test' in (w / path).read_text()
    top = next((d for d in (w / path).parents if list(d.glob('vite*.config.*')) or d == w))
    for _ in range(RUNS):
        if native:
            p = run(w, 'timeout', '120', 'node', '--test', '--test-reporter=tap', path, expect=None)
            bad += p.returncode != 0; failed.update(tap(p.stdout)); continue
        out.unlink(missing_ok=True)
        p = run(top, 'timeout', '120', 'node', w / 'node_modules/vitest/vitest.mjs', 'run', (w / path).relative_to(top),
                '--reporter=json', f'--outputFile={out}', expect=None)
        bad += p.returncode != 0
        if out.is_file():
            failed.update({t['fullName'].strip() for f in json.loads(out.read_text())['testResults'] for t in f['assertionResults'] if t['status'] == 'failed'})
    return bad, failed

def tap(text):
    """The failed tests of node:test's TAP output, each with the names of the tests around it."""
    above = []; failed = set()
    for line in text.splitlines():
        deep = (len(line) - len(line.lstrip(' '))) // 4; line = line.strip()
        if m := re.fullmatch(r'# Subtest: (.*)', line):
            above[deep:] = [re.sub(r'\\(.)', r'\1', m[1])]
        elif line.startswith('not ok ') and len(above) > deep and ' # TODO' not in line:
            failed.add(' > '.join(above[:deep + 1]))
    return failed
