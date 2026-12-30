"""Blocking checks for busy worktrees (032-1166)."""
from observe import *

BURSTS = [[ms] * 4 for ms in (100, 300, 500, 800)] + [[800, 100, 500, 300]]

def whole(selection, expected):
    if not selection['complete']:
        return False
    # Stable excludes the 140 manual browser files from verdict.testFiles, not from the selection.
    n = len(selection['testFiles'])
    check(n == expected, f'complete status with {n} files, expected {expected}')
    return True

def count():
    return sum(listing(A).values())

def status():
    return json.loads(sq(A, 'status', '--json', '.', expect=(0, 1, 3)))['selection']

def observe_burst(i, gaps, p, suffix, title, expected, note, failed):
    start = now(); told = None; first = True
    while now() - start < 45:
        text = event(A, 'PostToolBatch', 'Edit' if first else 'Read', new=suffix, path=p); first = False
        if told is None and any('FAIL  ' in line and title in line and p in line for line in text.splitlines()):
            told = round(now() - start, 3)
        s = status(); n = count()
        try:
            whole(s, expected)
        except Product as e:
            if not failed or failed[-1][0] != i:
                failed.append((i, str(e)))
        if n == expected and told is not None and any(
                f['path'] == p and f.get('verdict') == 'fail' and f['state'] == 'current' for f in s['testFiles']):
            break
        sleep(.4)
    note.append(f'{gaps} rows {n}, told {told}s, checked {now() - start:.1f}s')
    if now() - start >= 45:
        failed.append((i, 'no intact list and reported current failure within 45s'))

def quick():
    """Rotate the last file. The next burst fixes the previous failure, so each FAIL is new."""
    names = ('report-title', 'live-refetch', 'is-newer-version', 'format-relative', 'short-path')
    paths = [f'packages/web/src/lib/{name}.test.ts' for name in names]
    originals = {p: (A / p).read_text() for p in paths}
    with step('Quick saves') as note, no_oom():
        expected = count()
        check(expected >= 2400, f'need the pinned fixture list, got {expected}')
        whole(status(), expected)
        note.append(f'{expected} files'); failed = []
        try:
            for i, gaps in enumerate(BURSTS):
                paths.append(paths.pop(0)); title = f'quick save {i}'
                for j, p in enumerate(paths):
                    if j:
                        sleep(gaps[j - 1] / 1000)
                    suffix = f'\n// burst {i}\n'
                    if p == paths[-1]:
                        suffix += f"it('{title}', () => {{ throw Error('{title}') }});\n"
                    (A / p).write_text(originals[p] + suffix)
                observe_burst(i, gaps, p, suffix, title, expected, note, failed)
            check(not failed, f'bursts (zero-based): {failed}')
        finally:
            for p, text in originals.items():
                (A / p).write_text(text)
