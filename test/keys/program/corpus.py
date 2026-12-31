"""The validity cases that a project can hold, through the Rust program and
through stable, side by side (row 032-1249). Until this, no validity case ever
ran against Rust. corpus.py <kind>... --rust <squeal> --stable <plugin folder>
[--pythons <folder with an environment 3.10 and 3.13>] [--only <part of a name>]"""
import argparse
import json
import os
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from functools import partial
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from side import WAIT, Side, write  # noqa: E402
from starts import START_NAMES, start  # noqa: E402

# A field of a case that no project or command can express: the case is left out.
INNER = {
    'gate': 'the slots of the gate are an option of the adapter',
    'storeGone': 'a run whose store is gone is started by a host whose daemon died',
    'stop': 'a run is stopped at a moment only the harness knows',
    'timeoutMs': 'the time limit waits for a sign of the harness',
}
# Cases left out by name.
LEFT_OUT = {
    'whose log folder goes': 'the test removes the log folder of the harness, not that of a program',
}
# What the program decides by itself; the case runs without.
CHOSEN = {'lane', 'priority', 'workers', 'concurrency', 'checks', 'affected'}
DRIVEN = {'files', 'runs', 'include', 'argv', 'env', 'cwd', 'inherited', 'linkedOutside', 'coverage', 'outside', 'python',
          'venv', 'project'}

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
    ('git metadata cannot be read', r'^answer: status,', r'^3$', 'stable ends with a stack trace, Rust with a sentence'),
]
# Cases in which neither program stores a result.
NO_RESULT = {
    'runs in the test process': 'node --test gives no report for a file with --test-isolation=none; both say so and exit 3',
    'git metadata cannot be read': 'neither program starts there',
    'through a link that leads outside': 'Rust saves none, see above',
    'whose cwd is missing': 'it has no test file',
    'runs nothing': 'both refuse the project',
    'no Python environment': 'both refuse the project',
    'is refused': 'both refuse the project',
}


def left_out(name, case):
    """Why this case cannot be driven, or None. A field nobody knows ends the run."""
    for part, why in LEFT_OUT.items():
        if part in name:
            return why
    if case.get('coverage') is True:
        return 'coverage records are handed to a callback of the harness'
    for field in {*case, *(field for run in case['runs'] for field in run)}:
        if field in INNER:
            return INNER[field]
        if field not in DRIVEN | CHOSEN | {'edits', 'named'}:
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


def edit(side, edits):
    """A text, None to delete, no text to write the same again. Of a path that is only named, nothing changes."""
    for change in edits:
        file = side.root / change['path']
        if 'text' in change and change['text'] is None:
            file.unlink()
        elif 'text' in change or not change.get('named'):
            write(side.root, {change['path']: change['text'] if 'text' in change else file.read_text()})


def through(side, case):
    """What one program answers and stores: a first run, the edits of the case,
    an edit of every file, a new start."""
    answers, facts, keys = {}, {}, {}
    tests = sorted({f for run in case['runs'] for f in run['files']})

    def look(moment):
        answers[f'status, {moment}'] = side.status([t for t in tests if (side.root / t).is_file()])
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
        look('first')
        for i, run in enumerate(case['runs']):
            edits = run.get('edits') or run.get('named')
            if edits:
                edit(side, edits)
                look(f'edits {i}')
        names = {p for p in case['files'] if not p.startswith(('.git', 'node_modules/', 'meta/', 'env/'))}
        write(side.root, {p: (side.root / p).read_text() + '\n' for p in names if (side.root / p).is_file()})
        look('edited')
        side.stop()
        answers['start again'] = side.cli('start')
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


def node_test(case, _):
    return {'nodeTest': [{'include': ['test/*.test.mjs']} | {k: case[k] for k in ('include', 'argv', 'env', 'cwd') if k in case}]}


def pytest(case, pythons):
    own = {} if case.get('venv') else {'python': f'{pythons}/{case["python"]}'}
    return {'pytest': [{'include': ['**/test_*.py']} | own | case.get('project', {})]}


KINDS = {'node-test': node_test, 'pytest': pytest}


def one_case(kind, name, case, cached, sides, place, pythons, plant):
    config = KINDS[kind](case, pythons)
    for entries in config.values():
        entries[0]['name'] = 'validity'
    shell = case.get('inherited', {}) | ({'SQUEAL_OWN_COMPILE_CACHE': '1', 'NODE_COMPILE_CACHE': ''} if cached else {})
    files = {p: t.replace('<outside>', str(place / 'outside')) for p, t in case['files'].items()}
    links = {'.venv': f'{pythons}/{case["python"]}'} if case.get('venv') else {}
    found, logs = {}, []
    for which, command in sides.items():
        side = Side(which, command, place, files, config, shell, case.get('linkedOutside'), links, case.get('outside'))
        found[which] = through(side, case)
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
    p.add_argument('kinds', nargs='+', choices=[*KINDS, 'starts'])
    p.add_argument('--rust', required=True)
    p.add_argument('--stable', required=True)
    p.add_argument('--pythons')
    p.add_argument('--only', default='')
    p.add_argument('--at-once', type=int, default=3)
    a = p.parse_args()
    sides = {'stable': [f'{a.stable}/bin/squeal'], 'rust': [a.rust]}
    # Beside the folder for temporary files, never in it: what a test makes there is no input.
    top = Path(os.environ['TMPDIR']).resolve() / 'corpus'
    jobs = []
    for kind in a.kinds:
        of = 'node-test' if kind == 'starts' else kind
        printed = subprocess.run(['node', HERE / 'cases.mjs', f'adapter:{of}'], capture_output=True, text=True, check=True)
        cases = json.loads(printed.stdout)
        if kind == 'starts':
            files = {c['name']: c['input']['files'] for c in cases}
            for name in (n for n in START_NAMES if a.only in n):
                at = top / f's{len(jobs)}'
                jobs.append((name, partial(start, name, sides, at, f'{a.pythons}/3.13/bin/python', files)))
            continue
        plant = True
        for c in (c for c in cases if a.only in c['name']):
            why = left_out(c['name'], c['input'])
            if why:
                print(f'left out: {c["name"]}: {why}')
                continue
            at = top / f'c{len(jobs)}'
            jobs.append((c['name'], partial(one_case, kind, c['name'], c['input'], c.get('ownCompileCache'), sides, at,
                                            a.pythons, plant)))
            plant = False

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
