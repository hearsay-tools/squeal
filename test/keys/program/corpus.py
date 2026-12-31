"""The validity cases that a project can hold, through the Rust program and
through stable, side by side (row 032-1249). Until this, no validity case ever
ran against Rust. corpus.py --rust <squeal> --stable <plugin folder> [--only
<part of a name>] [--starts [--python <python with pytest>]]"""
import argparse
import json
import os
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from side import WAIT, Side, write  # noqa: E402
from starts import START_NAMES, start  # noqa: E402

# A field of a case that no project or command can express: the case is left out.
INNER = {
    'gate': 'the slots of the gate are an option of the adapter',
    'named': 'touches a file by name while the disk stays (second step: edits)',
}
INNER_RUN = {
    'storeGone': 'a run whose store is gone is started by a host whose daemon died',
    'stop': 'a run is stopped at a moment only the harness knows',
    'named': INNER['named'],
}
# Cases left out by name.
LEFT_OUT = {
    'whose log folder goes': 'the test removes the log folder of the harness, not that of a program',
}
# What the program decides by itself; the case runs without.
CHOSEN = {'lane', 'priority', 'workers', 'timeoutMs', 'concurrency'}
DRIVEN = {'files', 'include', 'argv', 'env', 'cwd', 'inherited', 'linkedOutside', 'coverage', 'runs'}

# Differences that are right as they are: part of the case's name, pattern of the
# fact, pattern of what Rust has there (as JSON), reason.
WANTED = [
    ('', r'^\w+: environment validity adapterVersion$', r'.', 'raised for the names below, so no key is the same as in stable'),
    ('a folder require is recorded', r'^answer|(state|stored)$', r'^0$|^\["pass"',
     'the test fails in stable, whose recorder loses the request (032-909)'),
    ('a computed folder require', r'list has box', r'true', 'names that were looked for and not there are inputs too (032-909)'),
    ('a tsx project', r'list has run/absent/y$', r'true', 'the same: tsx looks there first'),
    ('through a link that leads outside', r'^answer|key|(state|stored)$|list has src/', r'^3$|^true$|^"|^\[null|"stale"',
     'no result is saved of a file behind a link that leads outside; stable saves it and hears of no edit there (032-880)'),
    ('git metadata cannot be read', r'^answer: status', r'^3$', 'stable ends with a stack trace, Rust with a sentence'),
]
# Cases in which neither program stores a result.
NO_RESULT = {
    'runs in the test process': 'node --test gives no report for a file with --test-isolation=none; both say so and exit 3',
    'git metadata cannot be read': 'neither program starts there',
    'through a link that leads outside': 'Rust saves none, see above',
}


def left_out(name, case):
    """Why this case cannot be driven, or None. A field nobody knows ends the run."""
    for part, why in LEFT_OUT.items():
        if part in name:
            return why
    if case.get('coverage') is True:
        return 'coverage records are handed to a callback of the harness'
    for fields, inner, known in [(case, INNER, DRIVEN | CHOSEN), *((r, INNER_RUN, CHOSEN | {'files'}) for r in case['runs'])]:
        for field in fields:
            if field in inner:
                return inner[field]
            if field not in known:
                sys.exit(f'{name}: field "{field}" is neither driven nor left out with a reason')
    return None


def differences(name, stable, rust):
    """Every fact the two do not share, but for those wanted."""
    found = []
    for fact in sorted(stable.keys() | rust.keys()):
        a, b = stable.get(fact), rust.get(fact)
        wanted = (part in name and re.search(p, fact) and re.search(there, json.dumps(b)) for part, p, there, _ in WANTED)
        if a == b or any(wanted):
            continue
        found.append(f'{fact}\n        stable {json.dumps(a)[:400]}\n        rust   {json.dumps(b)[:400]}')
    return found


def through(side, files, tests):
    """What one program answers and stores: a first run, an edit of every file, a new start."""
    answers, facts, keys = {}, {}, {}

    def look(moment):
        found = side.settled()
        # The keys themselves differ, but they have to move at the same steps.
        for name in [k for k in found if k.endswith(' key')]:
            key, before = found[name], keys.get(name)
            found[name] = 'none' if key is None else 'as before' if key == before else 'new'
            keys[name] = key
        facts.update({f'{moment}: {k}': v for k, v in found.items()})

    try:
        answers['start'] = side.cli('start')
        answers['run'] = side.cli('run', '--all', '--wait', WAIT)
        answers['status'] = side.status(tests)
        look('first')
        write(side.root, {p: t + '\n' for p, t in files.items() if not p.startswith(('.git', 'node_modules/', 'meta/'))})
        answers['status after the edit'] = side.status(tests)
        look('edited')
        side.stop()
        answers['start again'] = side.cli('start')
        answers['status after the start'] = side.status(tests)
        look('again')
    finally:
        side.stop()
    return {f'answer: {k}': v for k, v in answers.items()} | facts


def planted(side):
    """Two faults written into the store of the Rust program have to be seen."""
    said = []
    row = side.rows('SELECT project, path, closure_paths FROM test_files ORDER BY path LIMIT 1')[0]
    short = json.dumps(json.loads(row['closure_paths'])[1:]).replace("'", "''")
    for what, query in [('one input left out of a list',
                         f"UPDATE test_files SET closure_paths='{short}' WHERE path='{row['path']}'"),
                        ('one wrong outcome',
                         "UPDATE results SET outcome=CASE outcome WHEN 'pass' THEN 'fail' ELSE 'pass' END")]:
        before = {f'again: {k}': v for k, v in side.facts().items()}
        side.rows(query, change=True)
        after = {f'again: {k}': v for k, v in side.facts().items()}
        seen = len(differences('', before, after))
        said.append(f'  planted, {what}: {seen} differences')
        if not seen:
            said.append('  RED: a planted fault was not seen')
    return said


def one_case(name, case, cached, sides, place, plant):
    tests = sorted({f for run in case['runs'] for f in run['files']})
    project = {'name': 'validity', 'include': case.get('include', ['test/*.test.mjs'])}
    project |= {k: case[k] for k in ('argv', 'env', 'cwd') if k in case}
    shell = case.get('inherited', {}) | ({'SQUEAL_OWN_COMPILE_CACHE': '1', 'NODE_COMPILE_CACHE': ''} if cached else {})
    found, logs = {}, []
    for which, command in sides.items():
        side = Side(which, command, place, case['files'], {'nodeTest': [project]}, shell, case.get('linkedOutside'))
        found[which] = through(side, case['files'], tests)
        logs += side.log
    bad = differences(name, found['stable'], found['rust'])
    results = [k for k, v in found['rust'].items() if k.endswith(' stored') and v[0]]
    said = [f'{"RED" if bad else "same"}: {name} ({len(found["rust"])} facts, {len(results)} results)']
    said += [f'    {d}' for d in bad[:14]] + ([f'    and {len(bad) - 14} more'] if len(bad) > 14 else [])
    said += [f'    | {line}' for line in logs] if bad else []
    if not results and not any(part in name for part in NO_RESULT):
        said.append('  RED: nothing was stored, so nothing was compared')
    return said + (planted(side) if plant else [])


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--rust', required=True)
    p.add_argument('--stable', required=True)
    p.add_argument('--only', default='')
    p.add_argument('--starts', action='store_true')
    p.add_argument('--python')
    p.add_argument('--at-once', type=int, default=3)
    a = p.parse_args()
    sides = {'stable': [f'{a.stable}/bin/squeal'], 'rust': [a.rust]}
    printed = subprocess.run(['node', HERE / 'cases.mjs', 'adapter:node-test'], capture_output=True, text=True, check=True)
    cases = json.loads(printed.stdout)
    # Beside the folder for temporary files, never in it: what a test makes there is no input.
    top = Path(os.environ['TMPDIR']).resolve() / 'corpus'
    jobs = []
    if a.starts:
        files = {c['name']: c['input']['files'] for c in cases}
        for i, name in enumerate(n for n in START_NAMES if a.only in n):
            jobs.append((name, lambda name=name, i=i: start(name, sides, top / f's{i}', a.python, files)))
    else:
        for i, c in enumerate(c for c in cases if a.only in c['name']):
            why = left_out(c['name'], c['input'])
            if why:
                print(f'left out: {c["name"]}: {why}')
                continue
            plant = not any(True for _ in jobs)
            jobs.append((c['name'], lambda c=c, i=i, plant=plant: one_case(c['name'], c['input'], c.get('ownCompileCache'), sides, top / f'c{i}', plant)))

    def run(job):
        try:
            said = job[1]()
        except Exception as e:  # noqa: BLE001 (one broken case must not hide the others)
            said = [f'RED: {job[0]}: broke with {e!r}'[:600]]
        print('\n'.join(said), flush=True)
        return any(line.lstrip().startswith('RED') for line in said)

    with ThreadPoolExecutor(a.at_once) as pool:
        red = sum(pool.map(run, jobs))
    print(f'{len(jobs)} driven, {red} red')
    sys.exit(1 if red or not jobs else 0)


if __name__ == '__main__':
    main()
