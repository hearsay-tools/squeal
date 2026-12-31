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
import time
from concurrent.futures import ThreadPoolExecutor
from functools import partial
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from side import WAIT, Side, write  # noqa: E402
from starts import START_NAMES, start  # noqa: E402

# A field of a case that no project or command can express: the case is left out.
CALLBACK = 'a callback of the harness, no output of a program'
MOMENT = 'a run is stopped at a moment only the harness knows'
INNER = {
    'gate': 'the slots of the gate are an option of the adapter',
    'storeGone': 'a run whose store is gone is started by a host whose daemon died',
    'removeTempDir': 'the harness removes the folder of an open instance',
    'timeoutMs': 'the time limit waits for a sign of the harness',
    'together': 'closures are asked for at one time',
    'stop': MOMENT, 'cancel': MOMENT, 'cancelBefore': MOMENT,
    'fileEndedThrows': CALLBACK, 'fileStarted': CALLBACK, 'teardown': CALLBACK,
}
# Cases left out by name.
LEFT_OUT = {
    'whose log folder goes': 'the test removes the log folder of the harness, not that of a program',
    'reports from two reporters': 'its conftest plays the reports of the plugin of stable, in which Rust has other fields',
    'cannot load the coverage provider': 'the harness hands over a provider that cannot be loaded',
}
# What the program decides by itself, or what the harness asks and the store shows; the case runs without.
CHOSEN = {'lane', 'priority', 'workers', 'concurrency', 'checks', 'affected', 'unwaited', 'environment', 'globalSetups',
          'listing', 'observe'}
DRIVEN = {'files', 'runs', 'include', 'argv', 'env', 'cwd', 'inherited', 'linkedOutside', 'coverage', 'outside', 'python',
          'venv', 'project', 'edits', 'named', 'touched', 'closures', 'closuresAfter', 'thereAndBack', 'exclude',
          'excludeProjects', 'install', 'linkedInstall', 'linkedPackages', 'hostWithDeniedEnv'}

# Differences that are right as they are, or known: pattern of the case's kind and name,
# of the fact and of what Rust has there (as JSON), reason.
WANTED = [
    ('', r' has ', r'^"not there"$', 'a name that was looked for and is not there is an input too (032-909; pytest: squeal-graph, python/graph.rs)'),
    ('^node-test', r': environment validity adapterVersion$', r'.', 'raised for these names, so no key is the same as in stable'),
    ('^pytest', r': environment validity (config hash|installedDependencies)$', r'^"[0-9a-f]{64}"$', 'the installed packages are in the key'),
    ('^pytest', r': environment validity nodeVersion$', r'^"native"$', 'no Node takes part in a run of pytest'),
    ('no (Python )?environment|is refused', r': environment ', r'^null$', 'a project that cannot run is not keyed at all'),
    ('PDM', r'^answer|test_project.py .*(state|stored)$', r'^[01]$|"pass"|import file mismatch',
     'three files of one name: which of them pytest cannot import depends on the files it gets in one run'),
    ('a rooted PDM include', r'build/.*test_hidden.py', r'.',
     'a broad include and one inside of a skipped folder: Rust lists what the second one names, stable does not'),
    ('a folder require is recorded', r'^answer|(state|stored)$', r'^0$|^\["pass"',
     'the test fails in stable, whose recorder loses the request (032-909)'),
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
    for field in {*case, *(field for run in case['runs'] for field in run)}:
        if field in INNER:
            return INNER[field]
        if field not in DRIVEN | CHOSEN:
            sys.exit(f'{name}: field "{field}" is neither driven nor left out with a reason')
    return None


def differences(name, stable, rust):
    """Every fact the two do not share, but for those wanted."""
    found = []
    for fact in sorted(stable.keys() | rust.keys()):
        a, b = stable.get(fact), rust.get(fact)
        wanted = (re.search(of, name) and re.search(p, fact) and re.search(there, json.dumps(b)) for of, p, there, _ in WANTED)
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
        elif 'text' in change or not change.get('named') and file.is_file():
            write(side.root, {change['path']: change['text'] if 'text' in change else file.read_text() + change.get('more', '')})


def meanwhile(side, touched, edits):
    """The first run, in which a test waits until the files have changed."""
    hold, started = side.place / 'hold', side.place / 'started'
    hold.write_text('')
    with ThreadPoolExecutor(1) as one:
        run = one.submit(side.cli, 'run', '--all', '--wait', WAIT)
        while not started.exists() and not run.done():
            time.sleep(.05)
        edit(side, [{'path': p, 'more': '\n'} for p in touched])
        edit(side, edits)
        time.sleep(1)
        hold.unlink()
        return run.result()


def through(side, case, during):
    """What one program answers and stores: a first run, the edits of the case,
    an edit of every file, a new start."""
    answers, facts, keys = {}, {}, {}
    asked = [f for run in case['runs'] for f in run['files']] + case.get('closures', [])
    tests = sorted({f if isinstance(f, str) else f['path'] for f in asked})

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
        first = case['runs'][0] if during and case['runs'] else {}
        if first.get('touched') or first.get('edits'):
            answers['run'] = meanwhile(side, first['touched'], first.get('edits', []))
        else:
            answers['run'] = side.cli('run', '--all', '--wait', WAIT)
        look('first')
        for i, run in enumerate(case['runs']):
            edits = run.get('edits') or run.get('named') or [{'path': p, 'more': '\n'} for p in run.get('touched', [])]
            if edits and run is not first:
                edit(side, edits)
                look(f'edits {i}')
        for i, change in enumerate(case.get('closuresAfter', {}).get('edits', []) + case.get('thereAndBack', [])):
            edit(side, [change])
            look(f'then {i}')
        names = {p for p in case['files'] if not p.startswith(('.git', 'node_modules/', 'meta/', 'env/'))}
        write(side.root, {p: (side.root / p).read_text() + '\n' for p in names if os.access(side.root / p, os.R_OK)})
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


def vitest(case, _):
    return {'vitest': {k: case[k] for k in ('exclude', 'excludeProjects') if k in case}}


KINDS = {'node-test': node_test, 'pytest': pytest, 'vitest': vitest}


def around(kind, case, place, pythons):
    """The links of a project and the files beside it."""
    links, beside = {}, {f'outside/{p}': t for p, t in {**case.get('outside', {}), **case.get('linkedOutside', {})}.items()}
    if case.get('linkedOutside'):
        links |= {'sub': place / 'outside', 'link.mjs': place / 'outside' / next(iter(case['linkedOutside']))}
    if case.get('venv'):
        links['.venv'] = f'{pythons}/{case["python"]}'
    if kind == 'vitest':
        own = (HERE.parents[2] / 'node_modules' / case.get('install', 'vitest')).resolve()
        if 'linkedInstall' in case:
            beside |= {f'elsewhere/node_modules/{p}': t for p, t in case['linkedInstall'].items()}
            links |= {'node_modules': place / 'elsewhere/node_modules', 'node_modules/vitest': own}
        else:
            links['node_modules/vitest'] = own
        for path, text in case.get('linkedPackages', {}).items():
            package = path.split('/')[0]
            beside[f'beside/{path}'] = text
            links[f'node_modules/{package}'] = place / 'beside' / package
    return links, beside


def one_case(kind, name, case, cached, sides, place, pythons, plant):
    config = KINDS[kind](case, pythons)
    for entries in config.values():
        if isinstance(entries, list):
            entries[0]['name'] = 'validity'
    if case.get('coverage') is True:
        config['coverage'] = {'enabled': True}
    shell = case.get('inherited', {}) | ({'SQUEAL_OWN_COMPILE_CACHE': '1', 'NODE_COMPILE_CACHE': ''} if cached else {})
    fill = {'<outside>': str(place / 'outside'), '$STARTED': json.dumps(f'{place}/started'), '$HOLD': json.dumps(f'{place}/hold')}
    files = dict(case['files'])
    for sign, text in fill.items():
        files = {p: t.replace(sign, text) for p, t in files.items()}
    links, beside = around(kind, case, place, pythons)
    found, logs = {}, []
    for which, command in sides.items():
        side = Side(which, command, place, files, config, shell, links, beside, 'node_modules\n' if kind == 'vitest' else '')
        if 'hostWithDeniedEnv' in case:
            (side.root / case['hostWithDeniedEnv']).chmod(0)
        found[which] = through(side, case, kind == 'vitest')
        logs += side.log
    bad = differences(f'{kind}: {name}', found['stable'], found['rust'])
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
