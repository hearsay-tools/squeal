"""Bounded readers and a startup mark across killed daemons and downgrades."""
import concurrent.futures
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import time
import traceback

from probe import Fixture, OUT, ROWS, W, call, save, stale_pass


class Gate:
    def __init__(self, f):
        self.f = f
        folder = f.dir / 'git-gate'
        folder.mkdir(exist_ok=True)
        self.armed = folder / 'armed'
        self.held = folder / 'held'
        self.held.unlink(missing_ok=True)
        self.armed.write_text('')
        git = folder / 'git'
        git.write_text('#!/bin/sh\ncase " $* " in *" ls-files "*)\n' +
                       f'if [ -e {shlex.quote(str(self.armed))} ]; then\n' +
                       f': >{shlex.quote(str(self.held))}\n' +
                       f'while [ -e {shlex.quote(str(self.armed))} ]; do /bin/sleep 0.01; done\nfi ;;\nesac\n' +
                       'exec /usr/bin/git "$@"\n')
        git.chmod(0o755)
        self.env = dict(f.env, PATH=str(folder) + ':' + f.env['PATH'])

    def start(self):
        self.process = subprocess.Popen([self.f.bin, 'start'], cwd=self.f.active, env=self.env,
                                        text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        end = time.monotonic() + 30
        while not self.held.exists() and time.monotonic() < end:
            time.sleep(.005)
        if not self.held.exists():
            raise RuntimeError('first ls-files was not reached')
        return self.f.snapshot()

    def release(self):
        self.armed.unlink(missing_ok=True)
        out, err = self.process.communicate(timeout=30)
        return dict(args=[str(self.f.bin), 'start'], code=self.process.returncode, out=out, err=err)


def readers(f):
    f.seed()
    f.stop()
    f.edit(True, 'gated-readers')
    gate = Gate(f)
    try:
        before = gate.start()
        queries = [['status'], ['status', 'tests/t00.test.mjs'], ['status', '--json'],
                   ['status', 'tests/t00.test.mjs', '--json'], ['status', '--at', 'HEAD'],
                   ['status', '--wait', '1000', 'tests/t00.test.mjs'], ['run', '--fast', '--wait', '1000']]
        def query(args):
            return f.cli(*args, timeout=20)
        with concurrent.futures.ThreadPoolExecutor(max_workers=7) as pool:
            calls = list(pool.map(query, queries))
        session = 'r1051-reader-' + f.side
        for phase, event in [('session-start', 'SessionStart'), ('post-tool-use', 'PostToolUse'), ('stop', 'Stop')]:
            payload = dict(cwd=str(f.active), session_id=session, hook_event_name=event,
                           tool_name='Edit', tool_input={'file_path': str(f.active / 'src/s00.mjs')},
                           tool_response={'ok': True}, source='resume')
            calls.append(f.cli('hook', 'codex', phase, stdin=json.dumps(payload), timeout=10))
        # A first look in another worktree must leave this registration's mark alone.
        peer = f.dir / 'seam-peer'
        f.git('worktree', 'add', '--detach', str(peer), 'good')
        (peer / 'node_modules').symlink_to(W / 'node_modules', target_is_directory=True)
        peer_start = f.cli('start', root=peer)
        after_peer = f.snapshot()
        f.cli('stop', root=peer)
        ended = gate.release()
        snap = f.snapshot()
        plain = f.plain()
        wrong = [i for i, r in enumerate(calls + [ended]) if stale_pass(r)]
        mark_ok = f.side != 'head' or bool(before['marker']) and after_peer['marker'] == before['marker']
        save(dict(type='readers', side=f.side, calls=calls + [peer_start, ended],
                  before=before, after_peer=after_peer, snapshot=snap, plain=plain,
                  oracle_ok=plain['valid'] and len(plain['failed']) == 5,
                  wrong_current_indexes=wrong, marker_isolation=mark_ok,
                  hook_seconds=[r['seconds'] for r in calls if r['args'][1:2] == ['hook']]))
    finally:
        if gate.armed.exists():
            gate.release()
        f.stop()


def migration(f, old):
    began = len(f.calls)
    f.bin = W / 'releases/head/squeal'
    f.env['SQUEAL_RUNNER_HOST'] = str(W / 'releases/head/host/cli/squeal.mjs')
    f.edit(False, 'migration-' + old)
    f.seed()
    f.stop()
    gate = Gate(f)
    try:
        before = gate.start()
        if not before['marker']:
            raise RuntimeError('no startup marker before kill')
        pid = f.kill()
        ended = gate.release()
        left = f.snapshot()
        if old == 'base':
            f.bin = W / 'releases/base/squeal'
            f.env['SQUEAL_RUNNER_HOST'] = str(W / 'releases/base/host/cli/squeal.mjs')
        else:
            wrapper = f.dir / 'stable-squeal'
            wrapper.write_text('#!/bin/sh\nexec ' + shlex.quote(shutil.which('node')) + ' ' +
                               shlex.quote(str(W / 'stable/plugins/claude-code/dist/cli/squeal.mjs')) + ' "$@"\n')
            wrapper.chmod(0o755)
            f.bin = wrapper
        version = f.cli('--version')
        old_start = f.cli('start')
        old_run = f.cli('run', '--all', '--wait', '120000', timeout=150)
        old_status = f.cli('status', '--wait', '60000', '.', timeout=75)
        f.stop()
        f.bin = W / 'releases/head/squeal'
        f.env['SQUEAL_RUNNER_HOST'] = str(W / 'releases/head/host/cli/squeal.mjs')
        head_start = f.cli('start')
        head_run = f.cli('run', '--all', '--wait', '120000', timeout=150)
        head_status = f.cli('status', '--wait', '60000', '.', timeout=75)
        after = f.snapshot()
        ok = bool(left['marker']) and not after['marker'] and all(r['code'] == 0 for r in
              [version, old_start, old_run, old_status, head_start, head_run, head_status])
        save(dict(type='migration', side='head', old=old, killed=pid, before=before,
                  left=left, after=after, calls=f.calls[began:] + [ended], match=ok))
    finally:
        if gate.armed.exists():
            gate.release()
        f.bin = W / 'releases/head/squeal'
        f.env['SQUEAL_RUNNER_HOST'] = str(W / 'releases/head/host/cli/squeal.mjs')
        f.stop()


fixtures = []
try:
    for side in ['base', 'head']:
        f = Fixture(side)
        fixtures.append(f)
        try:
            readers(f)
        except Exception as e:
            save(dict(type='error', side=side, mode='readers', error=str(e), error_trace=traceback.format_exc()))
    for old in ['base', 'stable']:
        try:
            migration(fixtures[-1], old)
        except Exception as e:
            save(dict(type='error', side='head', mode='migration-' + old, error=str(e), error_trace=traceback.format_exc()))
finally:
    for f in fixtures:
        f.close()
read_rows = [r for r in ROWS if r['type'] == 'readers']
old_rows = [r for r in ROWS if r['type'] == 'migration']
errors = [r for r in ROWS if r['type'] == 'error']
ok = (len(read_rows) == 2 and len(old_rows) == 2 and not errors and
      all(r['oracle_ok'] and r['marker_isolation'] and (r['side'] == 'base' or not r['wrong_current_indexes']) for r in read_rows) and
      all(r['match'] for r in old_rows))
summary = dict(type='seam-comparison', readers=len(read_rows), migrations=len(old_rows), errors=len(errors), match=ok)
save(summary)
(OUT / 'summary.json').write_text(json.dumps(summary, indent=2))
sys.exit(0 if ok else 1)
