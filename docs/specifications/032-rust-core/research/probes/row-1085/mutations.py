#!/usr/bin/env python3
"""One named assertion failure per required mechanism, in CI copies only."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess

ENGINE = 'crates/squeal-engine/src/assembly/'
CASES = [
    ('key-comparison', ENGINE+'later.rs',
     '&& now.is_some_and(|k| k.key == key)', '&& now.is_some()',
     'squeal-daemon', None, 'a_result_of_another_content_lists_nothing', True),
    ('peer-failure-rule', 'crates/squeal-daemon/src/test_news/proof.rs',
     'let passed = k.states.iter().all(|s| s.outcome != Outcome::Fail);', 'let passed = true;',
     'squeal-daemon', None, 'review_a_peer_failure_witness_is_not_a_recorded_local_match', False),
    ('confirm-failure', ENGINE+'complete.rs', 'held.insert(f);',
     'let _ = f; // Deliberately lose the confirmation demand.',
     'squeal-daemon', None, 'a_later_failure_of_another_worktree_runs_here_first', True),
    ('end-rest', ENGINE+'later.rs',
     'let look = self.state == State::Quiet && std::mem::take(&mut self.later.missed);',
     'let look = false && self.state == State::Quiet && std::mem::take(&mut self.later.missed);',
     'squeal-daemon', None, 'a_hook_at_rest_brings_what_was_stored_since', True),
    ('pause', ENGINE+'later.rs', 'const PAUSE_TIMES: u64 = 20;', 'const PAUSE_TIMES: u64 = 0;',
     'squeal-engine', None, 'a_run_of_many_files_costs_few_looks', False),
    ('inherited-pass-rule', 'crates/squeal-daemon/src/test_news/proof.rs',
     '(k.run.worktree == wt || passed)', '(k.run.worktree == wt && passed)',
     'squeal-cli', 'cli', 'each_hook_counts_a_result_that_another_worktree_made', False),
]


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--source', required=True)
    p.add_argument('--out', required=True)
    p.add_argument('--case', type=int, required=True)
    opt = p.parse_args()
    root, out = Path(opt.source).resolve(), Path(opt.out).resolve()
    out.mkdir(parents=True, exist_ok=False)
    label, path, old, new, package, target, name, ignored = CASES[opt.case]
    if opt.case == 0:
        # Two::new has just inherited A, which starts a ten-second pause.
        # Four seconds cannot distinguish a rejected post from a deferred look.
        target_file = root/'rust/crates/squeal-daemon/tests/registration/later.rs'
        original_tests = target_file.read_text()
        prefix, middle = original_tests.split('fn '+name+'() {', 1)
        body, suffix = middle.split('/// Its runners', 1)
        old_wait = 'thread::sleep(Duration::from_secs(4));'
        if body.count(old_wait) != 1:
            raise RuntimeError('key-filter observation window is not unique')
        target_file.write_text(prefix+'fn '+name+'() {'+
                              body.replace(old_wait, 'thread::sleep(Duration::from_secs(14));')+
                              '/// Its runners'+suffix)
    if opt.case == 1:
        target_file = root/'rust/crates/squeal-daemon/src/test_news/parity/witnesses.rs'
        original_tests = target_file.read_text()
        target_file.write_text(original_tests+Path(__file__).with_name('failure-witness.rs').read_text())
    args = ['cargo','test','--locked','-j','6','-p',package]
    if package == 'squeal-daemon':
        args += ['--features','dev-harness']
    args += ['--test',target] if target else ['--lib']
    args += ['--',name,'--test-threads=1']
    if ignored:
        args += ['--ignored']
    result = dict(mechanism=label, path=path, test=name, command=args)

    def run(which):
        try:
            process = subprocess.run(args, cwd=root/'rust', env=dict(os.environ, GIT_NO_REPLACE_OBJECTS='1'),
                                     capture_output=True, text=True, timeout=360)
            log = process.stdout+process.stderr
            (out/(which+'.log')).write_text(log.replace(str(root),'<source>'))
            return dict(code=process.returncode,
                        passed=bool(re.search(r'test .*'+name+r' \.\.\. ok', log)),
                        failed=bool(re.search(r'test .*'+name+r' \.\.\. FAILED', log)))
        except subprocess.TimeoutExpired:
            return dict(code=None, passed=False, failed=False, timeout=True)

    result['control'] = run('control')
    result['outcome'] = 'unverified-control'
    if result['control']['passed'] and result['control']['code'] == 0:
        file = root/'rust'/path
        original = file.read_text()
        if original.count(old) != 1:
            raise RuntimeError('mutation anchor is not unique: '+label)
        try:
            file.write_text(original.replace(old,new,1))
            result['mutant'] = run('mutant')
            result['outcome'] = 'killed' if result['mutant']['failed'] else 'survived-or-unverified'
        finally:
            file.write_text(original)
    if opt.case in [0,1]:
        target_file.write_text(original_tests)
    (out/'results.json').write_text(json.dumps(result,indent=2))
    print(json.dumps(result),flush=True)
    return int(result['outcome'] != 'killed')


if __name__ == '__main__':
    raise SystemExit(main())
