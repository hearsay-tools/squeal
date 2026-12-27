"""Run B: owned-daemon crashes and second-process writers on disposable stores.

Entry points: run(leg, runner, trees=3, crashes=40), or this script's CLI.
Nothing runs on import. common.World owns daemon startup, sessions and teardown.
"""

import argparse
from contextlib import closing
import json
import os
from pathlib import Path
import random
import signal
import sqlite3
import subprocess
import time

from common import World, emit


def _durable(w):
    # Read one snapshot, never change the live store or hold it across a CLI.
    with closing(sqlite3.connect(w.dbPath.resolve().as_uri() + '?mode=ro', uri=True,
                                 timeout=2)) as db:
        db.execute('BEGIN')
        tables = {r[0] for r in db.execute(
            "SELECT name FROM sqlite_schema WHERE type='table'")}
        return {name: [r[0] for r in db.execute('SELECT id FROM ' + name + ' ORDER BY id')]
                for name in ('runs', 'checkpoints', 'imports') if name in tables}


def _added(before, after):
    return {name: sorted(set(ids) - set(before.get(name, [])))
            for name, ids in after.items()}


def _alive(w):
    assert w.process is not None and w.process.pid > 1, 'NO_OWNED_DAEMON'
    assert w.process.poll() is None, ('OWNED_DAEMON_EXITED', w.process.returncode)


def _call(w, root, args, name, cli=None, timeout=40):
    began = time.monotonic()
    try:
        p = w.call(root, args, cli=cli, timeout=timeout)
    except subprocess.TimeoutExpired as e:
        # subprocess.run in World.call kills and drains its direct child.
        emit('writers-cli', leg=w.leg, name=name, root=str(root), args=args,
             code=None, timeout=timeout, out=_text(e.stdout), err=_text(e.stderr),
             ms=(time.monotonic() - began) * 1000, version_refusal=False)
        return None
    output = (p.stdout + '\n' + p.stderr).lower()
    refusal = any(s in output for s in (
        'wrong daemon version', 'different version', 'another version',
        'version mismatch', 'incompatible version', 'version, clone or incarnation'))
    emit('writers-cli', leg=w.leg, name=name, root=str(root), args=args,
         cli=[str(x) for x in cli] if isinstance(cli, list) else str(cli or w.cli),
         code=p.returncode, out=p.stdout, err=p.stderr,
         ms=(time.monotonic() - began) * 1000, version_refusal=refusal)
    return p


def _text(value):
    return value.decode(errors='replace') if isinstance(value, bytes) else value


def _discover(w, n, label, settle):
    before = w.stamp()
    for root in w.roots:
        w.write_dep(root, n)
        w.change_test(root, n)
    if settle:
        w.settle_all()
        assert w.stamp() > before, ('NEW_READ_DID_NOT_GROW', label, n, before, w.stamp())
    emit('writers-discovery', leg=w.leg, step=label, dependency=f'dep{n}.mjs',
         roots=[str(r) for r in w.roots], before=before, after=w.stamp(), settled=settle)
    return before


def _edit_and_check(w, n, root, label):
    # The test source stays fixed. Only the newly discovered runtime input moves.
    # A full checkpoint here would mask a lost affected-test invalidation.
    w.write_dep(root, n, bad=True)
    w.check_all(label + '-new-read-fails')
    w.hook(root)
    w.write_dep(root, n, bad=False)
    w.check_all(label + '-new-read-recovers')
    w.hook(root)


def _crashes(w, count, rng, numbers):
    killed = 0
    accepted = 0
    for i in range(count):
        label = f'crash-{i:02d}'
        n = next(numbers)
        old_stamp = _discover(w, n, label, settle=False)
        _alive(w)
        args = ['run', '--all' if i % 2 else '--fast', '--force']
        # Drain the non-waiting client before killing: its request can still be
        # running, but no client can auto-launch a detached replacement later.
        p = _call(w, w.roots[i % len(w.roots)], args, label + '-submit')
        accepted += int(p is not None and p.returncode == 0)
        _alive(w)
        delay_ms = rng.randrange(51)
        time.sleep(delay_ms / 1000)
        daemon = w.process
        # Popen.kill targets this owned child alone, never a process group/name.
        daemon.kill()
        code = daemon.wait(timeout=10)
        emit('writers-kill', leg=w.leg, step=label, pid=daemon.pid,
             signal='SIGKILL', code=code, delay_ms=delay_ms,
             dependency=f'dep{n}.mjs', submitted=p is not None and p.returncode == 0)
        assert code == -signal.SIGKILL, ('DAEMON_NOT_SIGKILLED', label, code)
        killed += 1
        w.restart()
        assert w.stamp() > old_stamp, ('CRASH_LOST_NEW_READ', label, n, old_stamp, w.stamp())
        _edit_and_check(w, n, w.roots[rng.randrange(len(w.roots))], label)
    return dict(sigkills=killed, cli_submissions_accepted=accepted)


def _foreign_run(w, n, root, name, args, cli=None):
    _discover(w, n, name, settle=True)
    _alive(w)
    before = _durable(w)
    p = _call(w, root, args, name, cli=cli)
    _alive(w)
    after = _durable(w)
    added = _added(before, after)
    # Exit zero alone is not evidence that a request or result committed.
    wrote = p is not None and p.returncode == 0 and bool(
        added.get('checkpoints') or added.get('runs'))
    row = dict(name=name, code=None if p is None else p.returncode,
               verified_write=wrote, added=added)
    emit('writers-foreign', leg=w.leg, root=str(root), **row)
    _edit_and_check(w, n, root, name)
    return row


def _stable_import(w, n, root, cli):
    name = 'stable-import'
    if cli is None:
        emit('writers-skipped', leg=w.leg, name=name, reason='REVIEW_STABLE_CLI not provided')
        return dict(name=name, skipped=True, verified_write=False)
    _discover(w, n, name, settle=True)
    parts = w.out.resolve() / 'stable-parts'
    bundle = w.out.resolve() / 'stable-results.json.gz'
    node = os.environ['SQUEAL_NODE']
    command = (['/bin/sh','-c','exec "$SQUEAL_NODE" --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr active.test.mjs quiet.test.mjs']
               if w.runner == 'node' else
               [node, str(root / 'node_modules/vitest/vitest.mjs'), 'run',
                'active.test.mjs', 'quiet.test.mjs', '--maxWorkers=1'])
    record = _call(w, root, ['ci', 'record', '--out', str(parts), '--', *command],
                   name + '-record', cli=cli, timeout=60)
    if record is None or record.returncode != 0:
        emit('writers-skipped', leg=w.leg, name=name, reason='stable CI recording failed')
        _edit_and_check(w, n, root, name + '-record-refused')
        return dict(name=name, skipped=True, verified_write=False,
                    record_code=None if record is None else record.returncode)
    export = _call(w, root, ['ci', 'export', '--parts', str(parts), '--out', str(bundle)],
                   name + '-export', cli=cli, timeout=60)
    if export is None or export.returncode != 0 or not bundle.is_file():
        emit('writers-skipped', leg=w.leg, name=name,
             reason='stable export failed or produced no bundle')
        _edit_and_check(w, n, root, name + '-export-refused')
        return dict(name=name, skipped=True, verified_write=False,
                    export_code=None if export is None else export.returncode)
    _alive(w)
    before = _durable(w)
    p = _call(w, root, ['import', str(bundle)], name, cli=cli, timeout=60)
    _alive(w)
    added = _added(before, _durable(w))
    wrote = p is not None and p.returncode == 0 and bool(added.get('imports'))
    row = dict(name=name, code=None if p is None else p.returncode,
               verified_write=wrote, added=added, bundle=str(bundle))
    emit('writers-foreign', leg=w.leg, root=str(root), **row)
    _edit_and_check(w, n, root, name)
    return row


def run(leg, runner='node', trees=3, crashes=40):
    if leg not in ('base', 'head') or runner not in ('node', 'vitest'):
        raise ValueError('leg must be base/head and runner node/vitest')
    if trees not in (2, 3) or not 40 <= crashes <= 240:
        raise ValueError('use two or three trees and 40..240 crashes')
    # Reset for each leg: base/head see exactly the same dependency/delay/root schedule.
    rng = random.Random(1031)
    numbers = iter(rng.sample(range(1, 256), 255))
    w = None
    summary = dict(leg=leg, runner=runner, seed=1031, requested_sigkills=crashes)
    try:
        # Retain the partially constructed owner too, if startup raises after
        # Popen: assignment from World(...) alone would lose its daemon handle.
        w = World.__new__(World)
        w.__init__(leg, runner, trees, 'writers-' + runner)
        emit('writers-begin', **summary, trees=trees, cli=str(w.cli), db=str(w.dbPath))
        _call(w, w.roots[0], ['--version'], 'local-version')
        summary.update(_crashes(w, crashes, rng, numbers))
        foreign = []
        for flag, name in (('--fast', 'second-process-run'), ('--all', 'second-process-run-all')):
            foreign.append(_foreign_run(
                w, next(numbers), w.roots[1], name,
                ['run', flag, '--force', '--wait', '20000']))
        beta_path = os.environ.get('REVIEW_BETA_BIN')
        if beta_path:
            beta = Path(beta_path).resolve()
            if not beta.is_file():
                raise FileNotFoundError(beta)
            _call(w, w.roots[0], ['--version'], 'beta233-version', cli=beta)
            for flag, name in (('--fast', 'beta233-run'), ('--all', 'beta233-run-all')):
                foreign.append(_foreign_run(
                    w, next(numbers), w.roots[-1], name,
                    ['run', flag, '--force', '--wait', '20000'], cli=beta))
        else:
            emit('writers-skipped', leg=leg, name='beta233', reason='REVIEW_BETA_BIN not provided')
        stable_path = os.environ.get('REVIEW_STABLE_CLI')
        stable = [os.environ['SQUEAL_NODE'], str(Path(stable_path).resolve())] if stable_path else None
        if stable is not None:
            _call(w, w.roots[0], ['--version'], 'stable-version', cli=stable)
        foreign.append(_stable_import(w, next(numbers), w.roots[1], stable))
        summary['foreign'] = foreign
        summary['coverage_complete'] = (len(foreign) == 5
                                        and all(r['verified_write'] for r in foreign))
        summary['status'] = 'complete' if summary['coverage_complete'] else 'incomplete-foreign-coverage'
        w.check_all('writers-final')
        emit('writers-summary', **summary)
        (w.out / 'writers-summary.json').write_text(json.dumps(summary, indent=2))
        return summary
    except BaseException as e:
        emit('writers-failed', **summary, error=repr(e))
        raise
    finally:
        if w is not None and hasattr(w, 'process'):
            w.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--leg', choices=('base', 'head', 'both'), default='both')
    parser.add_argument('--runner', choices=('node', 'vitest'), default='node')
    parser.add_argument('--trees', type=int, choices=(2, 3), default=3)
    parser.add_argument('--crashes', type=int, default=40)
    args = parser.parse_args()
    legs = ('base', 'head') if args.leg == 'both' else (args.leg,)
    results = [run(leg, args.runner, args.trees, args.crashes) for leg in legs]
    # Refusals remain explicit missing coverage, never a successful foreign-write run.
    return 0 if all(r['coverage_complete'] for r in results) else 3


if __name__ == '__main__':
    raise SystemExit(main())
