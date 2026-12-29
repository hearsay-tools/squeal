"""Independent 1127 live CLI probes. Raw JSON rows, no pass inferred from silence."""
import argparse
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import random
import shutil
import signal
import sqlite3
import subprocess as sp
import tempfile
import time
import traceback

SOURCE = Path(__file__).resolve().parents[1]
NODE = shutil.which('node')
HOST = SOURCE / 'plugins/claude-code/dist/cli/squeal.mjs'
STABLE = SOURCE / 'stable/plugins/claude-code/dist/cli/squeal.mjs'


def command(args, cwd, env=None, timeout=35):
    p = sp.run(list(map(str, args)), cwd=cwd, env=env, text=True,
               stdout=sp.PIPE, stderr=sp.PIPE, timeout=timeout)
    return {'code': p.returncode, 'out': p.stdout[-12000:], 'err': p.stderr[-4000:]}


def alive(pid):
    try:
        return Path(f'/proc/{pid}/stat').read_text().split(') ')[1][0] != 'Z'
    except (OSError, IndexError):
        return False


class Scene:
    def __init__(self, variant, n, seed, mixed=True, scope='user', trigger='edit', full=False):
        self.tmp = tempfile.TemporaryDirectory(prefix='r1127-', dir='/tmp')
        self.top = Path(self.tmp.name)
        self.marker = self.top.name
        self.gate = self.top / 'gate'
        self.gate.mkdir()
        self.runtime = self.top / 'run'
        self.runtime.mkdir(mode=0o700)
        self.mounted = full
        if full:
            slotdir = self.runtime / 'squeal'
            slotdir.mkdir(mode=0o700)
            mount = command(['sudo', 'mount', '-t', 'tmpfs', '-o', 'size=1m,mode=700', 'tmpfs', str(slotdir)], SOURCE)
            if mount['code']:
                raise RuntimeError(mount)
            command(['sudo', 'chown', str(os.getuid()), str(slotdir)], SOURCE)
        self.config = self.top / 'config/squeal'
        self.config.mkdir(parents=True)
        (self.config / 'config.json').write_text(json.dumps({
            'capacity': {'groupSlotScope': scope, 'backgroundShare': 1}}))
        self.env = dict(os.environ, HOME=str(self.top), TMPDIR=str(self.top),
                        XDG_RUNTIME_DIR=str(self.runtime),
                        XDG_CONFIG_HOME=str(self.config.parent),
                        SQUEAL_RUNNER_HOST=str(HOST), PROBE1127=self.marker)
        self.native = [str(SOURCE / 'bins' / variant)]
        self.stable = [NODE, '--disable-warning=ExperimentalWarning', str(STABLE)]
        self.roots = []
        self.cmds = {}
        self.errors = []
        self.seen = 0
        self.active = {}
        self.overlaps = []
        self.events = []
        self.requested = {}
        self.futures = []
        self.pool = concurrent.futures.ThreadPoolExecutor(max_workers=8)
        self.trigger = trigger
        for i in range(n):
            root = self.top / f'w{i}'
            if i < 2:
                root.mkdir()
                for args in [['init', '-q'], ['config', 'user.email', 'probe@example.invalid'],
                             ['config', 'user.name', 'Probe']]:
                    command(['git', *args], root)
                (root / '.gitignore').write_text('node_modules/\n')
                (root / 'package.json').write_text('{"type":"module"}')
                policy = {
                    'baseline': {'onStart': 'lookup-then-run-missing'},
                    'checks': [{'name': 'browser', 'runner': 'nodeTest',
                                'tests': ['**/x.test.mjs'], 'at': trigger,
                                'limits': {'maxParallel': 1}}],
                    'nodeTest': [{'name': 'app', 'node': NODE, 'include': ['**/*.test.mjs']}],
                    'coverage': {'enabled': False},
                    'runner': {'timeoutMs': 5000}}
                (root / 'squeal.config.json').write_text(json.dumps(policy))
                self.write(root, 0)
                command(['git', 'add', '.'], root)
                command(['git', 'commit', '-qm', 'seed'], root)
            else:
                parent = self.roots[0] if not mixed else self.roots[(i % 2)]
                command(['git', 'worktree', 'add', '-q', '--detach', str(root)], parent)
                self.write(root, 0)
            (root / 'node_modules').mkdir(exist_ok=True)
            self.roots.append(root)
            self.cmds[root] = self.stable if mixed and i % 2 == 1 else self.native

    def write(self, root, version):
        # Unique tracked bytes prevent legitimate result reuse across worktrees.
        text = f"""import test from 'node:test';
import {{ appendFileSync, existsSync }} from 'node:fs';
import {{ setTimeout }} from 'node:timers/promises';
const root = {json.dumps(root.name)}, version = {version};
const gate = {json.dumps(str(self.gate))};
function emit(kind) {{ appendFileSync(gate+'/events', JSON.stringify({{kind,root,version,pid:process.pid,at:Date.now()}})+'\\n'); }}
test('one slot', async () => {{
 emit('start');
 const by=Date.now()+20000;
 while(!existsSync(gate+'/go-'+root)) {{ if(Date.now()>by) throw Error('gate timed out'); await setTimeout(10); }}
 await setTimeout(180);
 emit('end');
}});
"""
        (root / 'x.test.mjs').write_text(text)

    def cli(self, root, *args, timeout=35, stable=None):
        cmd = self.cmds[root] if stable is None else self.stable if stable else self.native
        return command([*cmd, *args], root, self.env, timeout)

    def submit(self, root, *args):
        self.requested[root.name] = time.time() * 1000
        self.futures.append((root, args, self.pool.submit(self.cli, root, *args)))

    def poll(self):
        for pid in list(self.active):
            if not alive(pid):
                del self.active[pid]
        try:
            lines = (self.gate / 'events').read_text().splitlines()
        except FileNotFoundError:
            return
        for line in lines[self.seen:]:
            e = json.loads(line)
            self.events.append(e)
            if e['kind'] == 'start':
                old = [a for p, a in self.active.items() if alive(p)]
                if old:
                    self.overlaps.append({'new': e, 'with': old})
                self.active[e['pid']] = e
            else:
                self.active.pop(e['pid'], None)
            self.seen += 1

    def until(self, condition, seconds=35):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            self.poll()
            if condition():
                return True
            time.sleep(.015)
        self.poll()
        return bool(condition())

    def starts(self, root=None):
        return [e for e in self.events if e['kind'] == 'start'
                and (root is None or e['root'] == root.name)]

    def release(self, root=None):
        for r in ([root] if root else self.roots):
            (self.gate / ('go-' + r.name)).touch()

    def holder(self):
        for f in self.runtime.rglob('group.browser.0.lock'):
            try:
                db = sqlite3.connect(f'file:{f}?immutable=1', uri=True)
                row = db.execute('select pid from holder').fetchone()
                db.close()
                if row and alive(row[0]):
                    return row[0]
            except sqlite3.Error:
                pass
        # Base has no group permit. Follow the runner's parent chain.
        if self.starts():
            pid = self.starts()[0]['pid']
            for _ in range(8):
                try:
                    if b'/bins/' in Path(f'/proc/{pid}/cmdline').read_bytes():
                        return pid
                    pid = int(Path(f'/proc/{pid}/stat').read_text().split(') ')[1].split()[1])
                except (OSError, ValueError):
                    break
        return None

    def close(self):
        self.release()
        for root, args, future in self.futures:
            try:
                result = future.result(timeout=40)
                if result['code'] not in (0, 1, 3):
                    self.errors.append({'root': root.name, 'args': args, **result})
            except Exception as e:
                self.errors.append(str(e))
        for root in reversed(self.roots):
            if root.exists():
                try:
                    self.cli(root, 'stop', timeout=10)
                except Exception:
                    pass
        # Kill only this disposable scene's processes. Never touch other jobs.
        for p in Path('/proc').iterdir():
            if p.name.isdigit() and int(p.name) != os.getpid():
                try:
                    if f'PROBE1127={self.marker}'.encode() + b'\0' in (p / 'environ').read_bytes():
                        os.kill(int(p.name), signal.SIGKILL)
                except (PermissionError, ProcessLookupError, FileNotFoundError):
                    pass
        self.pool.shutdown(wait=True)
        if self.mounted:
            command(['sudo', 'umount', str(self.runtime / 'squeal')], SOURCE)
        self.tmp.cleanup()


def exercise(variant, seed, fault=None):
    rng = random.Random(seed)
    n = 2 if fault else rng.randint(2, 6)
    mixed = fault is None and seed % 3 != 0
    scope = 'user'  # Cross-repository exclusion is the strongest form.
    scene = Scene(variant, n, seed, mixed=mixed, scope=scope, full=fault == 'full')
    row = {'variant': variant, 'seed': seed, 'fault': fault, 'n': n, 'mixed': mixed}
    try:
        s = scene
        first = s.roots[1] if mixed else s.roots[0]
        s.submit(first, 'start')
        if not s.until(lambda: bool(s.starts(first))):
            raise RuntimeError('first test never started')
        rest = [r for r in s.roots if r != first]
        for r in rest:
            s.submit(r, 'start')
        s.until(lambda: any(s.starts(r) for r in rest), seconds=.8)
        waiting = [r for r in rest if not s.starts(r)]
        if waiting:
            s.write(waiting[-1], 1)
            row['edited_waiter'] = waiting[-1].name
        if fault in ('full', 'permission'):
            lockdir = s.runtime / 'squeal'
            if fault == 'permission':
                lockdir.chmod(0)
                s.until(lambda: False, seconds=2.3)
                lockdir.chmod(0o700)
            else:
                # Fill the filesystem that already owns the live lock inodes.
                try:
                    with (lockdir / 'filler').open('wb') as f:
                        while True:
                            f.write(bytes(65536))
                except OSError:
                    pass
                s.until(lambda: False, seconds=2.4)
                (lockdir / 'filler').unlink()
        if fault == 'crash':
            os.kill(s.starts(first)[0]['pid'], signal.SIGKILL)
        elif fault == 'cancel':
            s.write(first, 1)
        elif fault == 'timeout':
            s.until(lambda: not alive(s.starts(first)[0]['pid']), seconds=9)
        elif fault == 'remove':
            # Retain the git directory of the other independent clone.
            shutil.rmtree(first)
        elif fault == 'stop':
            row['action'] = s.cli(first, 'stop')
        elif fault == 'daemon-kill':
            pid = s.holder()
            if pid is None:
                raise RuntimeError('no daemon PID')
            os.kill(pid, signal.SIGKILL)
            row['killed_daemon'] = pid
        elif fault == 'update':
            row['action'] = s.cli(first, 'start', stable=True)
        elif fault is None:
            if seed % 7 == 0:
                s.write(first, 1)
                row['cancelled'] = first.name
            if seed % 11 == 0:
                pid = s.holder()
                if pid:
                    os.kill(pid, signal.SIGKILL)
                    row['killed_daemon'] = pid
            elif seed % 13 == 0:
                os.kill(s.starts(first)[0]['pid'], signal.SIGKILL)
                row['killed_test'] = s.starts(first)[0]['pid']
        s.release()
        if os.environ.get('REVIEW1127_ROUND2') and row.get('killed_daemon'):
            row['owner_restarts']=True
            for root in s.roots:
                s.submit(root,'start')
        complete = s.until(lambda: all(s.starts(r) for r in rest) and not s.active, seconds=100)
        s.poll()
        # Also compare completed intervals by timestamps. A blocking CLI call
        # must not hide an overlap whose two processes ended before the poll.
        ends = {(e['root'], e['pid'], e['version']): e['at'] for e in s.events if e['kind'] == 'end'}
        timestamp_overlaps = []
        for i, a in enumerate(s.starts()):
            for b in s.starts()[i + 1:]:
                end = ends.get((a['root'], a['pid'], a['version']))
                if end is not None and b['at'] < end:
                    timestamp_overlaps.append({'new': b, 'with': a, 'end': end})
        row['complete'] = complete
        row['lost'] = [r.name for r in rest if not s.starts(r)]
        row['overlaps'] = s.overlaps
        row['timestamp_overlaps'] = timestamp_overlaps
        row['events'] = s.events
        row['longest_wait_ms'] = max((e['at'] - s.requested[e['root']]
                                      for e in s.starts()), default=0)
        if os.environ.get('REVIEW1127_ROUND2') and complete:
            from round2_audit import audit
            row['audit']=audit(s)
        row['edit_seen'] = (not waiting or any(e['root'] == waiting[-1].name and e['version'] == 1
                                              for e in s.starts()))
        if s.roots[-1].exists():
            row['status'] = s.cli(s.roots[-1], 'status', '--json', timeout=10)
    except Exception:
        row['probe_error'] = traceback.format_exc()
    finally:
        scene.close()
        row['command_errors'] = scene.errors
    return row


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--variant', default='head')
    parser.add_argument('--series', type=int, default=1)
    parser.add_argument('--seed', type=int, default=0)
    parser.add_argument('--fault')
    parser.add_argument('--out', required=True)
    args = parser.parse_args()
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    for i in range(args.series):
        row = exercise(args.variant, args.seed * 1000 + i + 1, args.fault)
        text = json.dumps(row, separators=(',', ':'))
        with out.open('a') as f:
            f.write(text + '\n')
        print(text, flush=True)


if __name__ == '__main__':
    main()
