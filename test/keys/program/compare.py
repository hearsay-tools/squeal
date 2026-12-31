"""What the stores of the two programs do not share, and whether a planted fault is seen."""
import json
import re

from known import WANTED
from side import ABSENT


def differences(name, stable, rust):
    """Every fact the two do not share, but for those wanted, and how many inputs only Rust has:
    names that were looked for and are not there (032-909), files that ran, fields of the
    environment. Such an input costs a run at most; one that is missing would be a fault."""
    found, more = [], 0
    for fact in sorted(stable.keys() | rust.keys()):
        a, b = stable.get(fact), rust.get(fact)
        if a == b:
            continue
        # A setup file is in the environment, which is in each key of the project.
        listed = re.fullmatch(r'([\w ]+: )([^:]*):\S+ list has (.*)', fact)
        if a is None and re.search(r' has |: environment ', fact):
            more += 1
        elif b is None and listed and rust.get('{}environment {} files has {}'.format(*listed.groups())) not in (None, ABSENT):
            continue
        elif not any(re.search(of, name) and re.search(p, fact) and re.search(there, json.dumps(b)) for of, p, there, _ in WANTED):
            found.append(f'{fact}\n        stable {json.dumps(a)[:400]}\n        rust   {json.dumps(b)[:400]}')
    return found, more


def planted(side):
    """Two faults written into the store of the Rust program have to be seen."""
    said = []
    row = side.rows('SELECT project, path, closure_paths FROM test_files ORDER BY path LIMIT 1')[0]
    short = json.dumps([p for p in json.loads(row['closure_paths']) if p != row['path']]).replace("'", "''")
    for what, query in [('one input left out of a list',
                         f"UPDATE test_files SET closure_paths='{short}' WHERE path='{row['path']}'"),
                        ('one wrong outcome',
                         "UPDATE results SET outcome=CASE outcome WHEN 'pass' THEN 'fail' ELSE 'pass' END")]:
        before = {f'again: {k}': v for k, v in side.facts().items()}
        side.rows(query, change=True)
        after = {f'again: {k}': v for k, v in side.facts().items()}
        seen = len(differences('', before, after)[0])
        said.append(f'  planted, {what}: {seen} differences')
        if not seen:
            said.append('  RED: a planted fault was not seen')
    return said
