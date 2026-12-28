"""One focused review mutation on the exact row-1108 r2 candidate.

Run only on a disposable GitHub Linux checkout with Node on PATH. The named
candidate test runs first without changes. Then Listing::revealed returns false
and the same test runs again. Product source is restored in finally. No retry,
fixture change, dependency install, broad test run or test-result rewrite occurs.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys
import time

PIN = 'ab4014d2b0c8040a73aaf1cbbc88bcd3ff1413b3'
TEST = 'nested_file_becomes_an_exact_input_after_activation'
SOURCE = Path('rust/crates/squeal-engine/src/listing/mod.rs')
OLD = '''    pub(crate) fn revealed(&self, pass: &Pass) -> bool {
        !self.rules.outside.is_subset(&pass.rules.outside)
    }'''
NEW = '''    pub(crate) fn revealed(&self, pass: &Pass) -> bool {
        // Review mutation: suppress the opaque-to-exact transition.
        false
    }'''

os.environ['GIT_NO_REPLACE_OBJECTS'] = '1'
node = shutil.which('node')
if node is None:
    raise SystemExit('UNVERIFIED: Node not available on PATH')
os.environ['SQUEAL_NODE'] = node
head = sp.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip()
if head != PIN:
    raise SystemExit(f'UNVERIFIED: expected exact head {PIN}, found {head}')
committed = sp.check_output(['git', 'show', f'{PIN}:{SOURCE.as_posix()}'], text=True)
original = SOURCE.read_text()
if original != committed:
    raise SystemExit('UNVERIFIED: target production source was already modified')
if original.count(OLD) != 1:
    raise SystemExit('UNVERIFIED: candidate revealed() source does not match expected spelling')


def run(label):
    command = ['cargo', 'test', '--locked', '-j', '4', '-p', 'squeal-engine',
               '--test', 'assembly', TEST, '--', '--ignored', '--nocapture',
               '--test-threads=1']
    print('REVEALED_COMMAND', json.dumps(dict(label=label, commit=head, command=command,
                                           test=TEST, fixtureChanges=[])), flush=True)
    start = time.monotonic()
    try:
        result = sp.run(command, cwd='rust', text=True, stdout=sp.PIPE,
                        stderr=sp.STDOUT, timeout=180)
    except sp.TimeoutExpired as error:
        output = error.stdout or b''
        if isinstance(output, bytes):
            output = output.decode(errors='replace')
        print(output, end='' if output.endswith('\n') else '\n', flush=True)
        print('REVEALED_RESULT', json.dumps(dict(label=label, verdict='TIMEOUT_UNVERIFIED',
                                               elapsedSeconds=round(time.monotonic()-start, 3))), flush=True)
        return 'unverified'
    output = result.stdout
    print(output, end='' if output.endswith('\n') else '\n', flush=True)
    ran_one = 'running 1 test' in output
    named_fail = TEST in output and 'test result: FAILED. 0 passed; 1 failed;' in output
    named_pass = TEST in output and 'test result: ok. 1 passed; 0 failed;' in output
    if result.returncode == 0 and ran_one and named_pass:
        verdict = 'CONTROL_PASS' if label == 'control' else 'GREEN_GAP'
    elif label == 'mutant' and result.returncode != 0 and ran_one and named_fail:
        verdict = 'NAMED_TEST_RED_REQUIRES_PANIC_INSPECTION'
    else:
        verdict = 'CONTROL_FAILED_UNVERIFIED' if label == 'control' else 'BUILD_OR_HARNESS_FAILURE_UNVERIFIED'
    print('REVEALED_RESULT', json.dumps(dict(label=label, commit=head, test=TEST,
                                           exit=result.returncode, verdict=verdict,
                                           elapsedSeconds=round(time.monotonic()-start, 3))), flush=True)
    return verdict


try:
    control = run('control')
    if control != 'CONTROL_PASS':
        raise SystemExit('Control did not pass; no mutation result can be counted')
    SOURCE.write_text(original.replace(OLD, NEW))
    mutant = run('mutant')
    if mutant not in ('GREEN_GAP', 'NAMED_TEST_RED_REQUIRES_PANIC_INSPECTION'):
        raise SystemExit('Mutation remains unverified; inspect preceding output')
finally:
    SOURCE.write_text(original)
    print('REVEALED_RESTORED', json.dumps(dict(path=SOURCE.as_posix(), restored=SOURCE.read_text() == committed)), flush=True)
