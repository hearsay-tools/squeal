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

def quick():
    """Rotate the last file. The next burst fixes the previous failure, so each FAIL is new."""
    names = ('report-title', 'live-refetch', 'is-newer-version', 'format-relative', 'short-path')
    paths = [f'packages/web/src/lib/{name}.test.ts' for name in names]
    originals = {p: (A / p).read_text() for p in paths}
    count = lambda: sum(listing(A).values())
    status = lambda: json.loads(sq(A, 'status', '--json', '.', expect=(0, 1, 3)))['selection']
    with step('Quick saves') as note:
        expected = count()
        check(expected >= 2400, f'need the pinned fixture list, got {expected}')
        whole(status(), expected)
        note.append(f'{expected} files')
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
                end = now() + 45; told = False; first = True
                while now() < end:
                    text = event(A, 'PostToolBatch', 'Edit' if first else 'Read', new=suffix, path=p); first = False
                    told |= any('FAIL  ' in line and title in line and p in line for line in text.splitlines())
                    s = status(); n = count(); whole(s, expected)
                    if n == expected and told and any(
                            f['path'] == p and f.get('verdict') == 'fail' and f['state'] == 'current' for f in s['testFiles']):
                        break
                    sleep(.4)
                note.append(f'{gaps} rows {n}, told {told}, {now() - end + 45:.1f}s')
                check(now() < end, 'no intact list and reported current failure within 45s')
        finally:
            for p, text in originals.items():
                (A / p).write_text(text)
