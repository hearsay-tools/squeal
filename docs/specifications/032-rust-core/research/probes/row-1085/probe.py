#!/usr/bin/env python3
"""Independent two/three-worktree comparison. Disposable GitHub runners only.

Each counted round owns a new clone and scratch HOME. The plain Vitest JSON,
status packets, hook packets, stored keys and run origins are retained. Missing
answers remain missing. This script never changes the installation or source.
"""
import argparse
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import random
import re
import signal
import sqlite3
import subprocess
import tempfile
import threading
import time


class SetupError(Exception):
    pass


def command(args, cwd, env, stdin=None, timeout=60):
    began = time.monotonic()
    try:
        p = subprocess.run(list(map(str, args)), cwd=cwd, env=env, input=stdin,
                           capture_output=True, text=True, timeout=timeout)
        return dict(code=p.returncode, stdout=p.stdout, stderr=p.stderr,
                    ms=round((time.monotonic()-began)*1000, 3))
    except subprocess.TimeoutExpired:
        return dict(code=None, timeout=True, ms=round((time.monotonic()-began)*1000, 3))


class Trial:
    def __init__(self, opt, number):
        self.opt, self.number = opt, number
        self.source = Path(opt.source).resolve()
        self.binary = Path(opt.binary).resolve()
        self.out = Path(opt.out).resolve() / str(number)
        self.out.mkdir(parents=True, exist_ok=False)
        self.scratch = Path(tempfile.mkdtemp(prefix="row1085-"))
        self.root = self.scratch / "writer"
        self.root.mkdir()
        self.env = dict(PATH=os.environ['PATH'], LANG='C.UTF-8', CI='true',
                        GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1',
                        GIT_TERMINAL_PROMPT='0',
                        SQUEAL_RUNNER_HOST=str(self.source / 'plugins/claude-code/dist/cli/squeal.mjs'))
        for key in ['HOME', 'TMPDIR', 'XDG_RUNTIME_DIR', 'XDG_CONFIG_HOME',
                    'XDG_CACHE_HOME', 'XDG_DATA_HOME', 'XDG_STATE_HOME']:
            path = self.scratch / key.lower()
            path.mkdir(mode=0o700)
            self.env[key] = str(path)
        self.db = self.root / '.git/squeal/store.sqlite'
        self.roots = [self.root]
        self.lock = threading.Lock()
        self.stop = threading.Event()
        self.samples, self.packets = [], []
        self.oracles = {}
        self.requests = []
        self.generations = {}
        self.start = time.monotonic()
        self.rand = random.Random(1085000+number)
        self.variant = opt.variant if opt.variant is not None else number % 14
        self.phase = 'prepare'

    def record(self, kind, **data):
        row = dict(kind=kind, round=self.number, phase=self.phase,
                   t=round(time.monotonic()-self.start, 6), **data)
        text = json.dumps(row).replace(str(self.scratch), '<scratch>').replace(str(self.source), '<source>')
        with self.lock:
            with (self.out / 'observations.jsonl').open('a') as f:
                f.write(text+'\n')
        return row

    def run(self, root, *args, stdin=None, timeout=40):
        p = command([self.binary, *args], root, self.env, stdin, timeout)
        self.record('command', root=root.name, args=args, result=p)
        return p

    def git(self, *args, root=None):
        p = command(['git', *args], root or self.root, self.env)
        if p['code'] != 0:
            raise SetupError(str(p))
        return p['stdout'].strip()

    def put(self, root, path, text):
        dest = root / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        self.generations[root.name] = self.generations.get(root.name,0)+1
        dest.write_text(text)
        self.generations[root.name] += 1
        self.record('write', root=root.name, path=path, sha=hashlib.sha256(text.encode()).hexdigest())

    def remove(self, root, path):
        self.generations[root.name] = self.generations.get(root.name,0)+1
        (root/path).unlink()
        self.generations[root.name] += 1
        self.record('unlink', root=root.name, path=path)

    def tree(self, root):
        h = hashlib.sha256()
        for path in sorted(root.rglob('*')):
            rel = path.relative_to(root)
            if rel.parts[0] in ['.git', 'node_modules'] or not path.is_file():
                continue
            h.update(str(rel).encode())
            try:
                h.update(path.read_bytes())
            except FileNotFoundError:
                return 'changing'
        lock = root / 'node_modules/.yarn-state.yml'
        if lock.exists():
            h.update(lock.read_bytes())
        return h.hexdigest()

    def sql(self, query, args=()):
        with sqlite3.connect(f'file:{self.db}?mode=ro', uri=True, timeout=2) as db:
            db.row_factory = sqlite3.Row
            return [dict(r) for r in db.execute(query, args)]

    def keys(self):
        return self.sql('SELECT w.root,k.path,k.key,k.pending FROM test_file_keys k JOIN worktrees w ON w.id=k.worktree_id ORDER BY w.root,k.path')

    def snapshot(self, root, wait=False):
        generation = self.generations.get(root.name,0)
        before = self.tree(root)
        args = ['status', '--json', '.']
        if wait:
            args += ['--wait', '1']
        p = self.run(root, *args, timeout=6)
        after = self.tree(root)
        try:
            j = json.loads(p.get('stdout', ''))
            rows = j['selection']['testFiles']
        except (ValueError, KeyError, TypeError):
            self.record('unreadable-status', root=root.name, result=p)
            return None
        current = {r['path']: r.get('verdict') for r in rows if r['state'] == 'current'}
        row = self.record('snapshot', root=root.name, tree=after, crossed=before != after or generation % 2 != 0 or generation != self.generations.get(root.name,0),
                          generationBefore=generation, generationAfter=self.generations.get(root.name,0),
                          noVerdict=j.get('selection',{}).get('result')=='none',
                          reason=j.get('selection',{}).get('reason'), commandCode=p['code'],
                          current=current, counts=j.get('testFileCounts'),
                          revision=j.get('revision'), listed=j.get('testFilesListed'),
                          rows=rows)
        with self.lock:
            self.samples.append(row)
        return rows

    def hook(self, root, entry, event, bracket=True):
        use = str(time.monotonic_ns())
        packet = dict(session_id='row1085-'+str(self.number)+'-'+root.name, cwd=str(root),
                      transcript_path=str(self.scratch / (root.name+'.jsonl')),
                      permission_mode='default', source='startup', hook_event_name=event,
                      stop_hook_active=False, tool_calls=[dict(tool_name='Read',
                      tool_input=dict(file_path=str(root / 'src/shared.mjs')),
                      tool_use_id=use, tool_output='ok', tool_output_error=False)])
        before = self.snapshot(root) if bracket else None
        witnesses_before = self.sql("SELECT c.test_path,s.origin_kind,s.outcome FROM known_states s JOIN worktrees w ON w.id=s.worktree_id JOIN checks c ON c.id=s.check_id WHERE w.root=? AND s.outcome='fail'",(str(root),))
        phase = self.phase
        p = self.run(root, 'hook', 'claude-code', entry, stdin=json.dumps(packet), timeout=6)
        after = self.snapshot(root) if bracket else None
        try:
            j = json.loads(p.get('stdout', ''))
            text = j.get('hookSpecificOutput', {}).get('additionalContext', j.get('reason', ''))
        except (ValueError, AttributeError):
            text = p.get('stdout', '')
        counts = re.search(r'(\d+) of (\d+) test files are current|all (\d+) test files are current', text)
        stated = int(counts.group(1) or counts.group(3)) if counts else None
        actual = [sum(r['state'] == 'current' for r in rows) for rows in [before, after] if rows is not None]
        stable = len(actual) == 2 and actual[0] == actual[1]
        told = re.findall(r'(?m)^\s*(FAIL|PASS)\s+.*probe-(\d+)', text)
        failed_paths = ['test/t'+name.zfill(3)+'.test.mjs' for verdict,name in told if verdict=='FAIL']
        witnesses = self.sql("SELECT c.test_path,s.origin_kind,s.outcome FROM known_states s JOIN worktrees w ON w.id=s.worktree_id JOIN checks c ON c.id=s.check_id WHERE w.root=? AND s.outcome='fail'",(str(root),)) if failed_paths else []
        own_before = {r['test_path'] for r in witnesses_before if r['origin_kind']=='own'}
        own = {r['test_path'] for r in witnesses if r['origin_kind']=='own'}
        row = self.record('hook', root=root.name, event=event, response=p,
                          failureOwn=all(path in own_before for path in failed_paths),
                          failureAbsentAfter=any(path not in own for path in failed_paths),
                          failureDuringCall=any(path not in own_before and path in own for path in failed_paths),
                          failureWitness=witnesses, failureWitnessBefore=witnesses_before, phaseAtCall=phase,
                          stated=stated, actual=actual,
                          countMismatch=stable and stated is not None and stated != actual[0],
                          told=told)
        with self.lock:
            self.packets.append(row)

    def poll(self):
        n = 0
        while not self.stop.is_set():
            for root in self.roots:
                if self.stop.is_set():
                    break
                self.snapshot(root, wait=n % 5 == 4)
            n += 1
            self.stop.wait(.15)

    def hooks(self):
        n = 0
        entries = [('post-tool-batch', 'PostToolBatch'), ('stop', 'Stop')]
        while not self.stop.is_set():
            for root in self.roots:
                if self.stop.is_set():
                    break
                self.hook(root, *entries[n % 2])
            n += 1
            self.stop.wait(.35)

    def truth(self, root, label):
        path = self.out / f'truth-{root.name}-{label}.json'
        p = command(['node', self.source / 'node_modules/vitest/vitest.mjs', 'run',
                     '--reporter=json', '--outputFile', path], root, self.env, timeout=60)
        self.record('plain-vitest', root=root.name, label=label, result=p)
        if p['code'] not in [0, 1] or not path.exists():
            raise SetupError('plain Vitest unavailable')
        raw = json.loads(path.read_text())
        result = {str(Path(r['name']).relative_to(root)): {'passed':'pass','failed':'fail'}.get(r['status'])
                  for r in raw.get('testResults', [])}
        path.write_text(json.dumps(raw).replace(str(self.scratch), '<scratch>').replace(str(self.source), '<source>'))
        if len(result) != 200 or None in result.values():
            raise SetupError('plain oracle did not answer all 200 files')
        fingerprint = self.tree(root)
        self.oracles.setdefault(root.name, {})[fingerprint] = result
        self.record('oracle', root=root.name, tree=fingerprint, truth=result, label=label)
        return result

    def until_listed(self, root):
        end = time.monotonic()+25
        while time.monotonic() < end:
            rows = self.snapshot(root)
            if rows is not None and len(rows) == 200 and self.keys_for(root):
                return rows
            time.sleep(.1)
        raise SetupError('200 keyed files never listed')

    def keys_for(self, root):
        return {r['path']:r['key'] for r in self.keys() if r['root'] == str(root) and r['key']}

    @staticmethod
    def helper(mode, first=0):
        return f'export const value=i=>{mode}&&i>={first}&&i<{first+3}?1:0;\n'

    def install(self, root):
        modules = root / 'node_modules'
        modules.mkdir()
        (modules / 'vitest').symlink_to(self.source / 'node_modules/vitest', target_is_directory=True)
        # An installed lock, the surface that Squeal fingerprints. A root
        # pnpm-lock.yaml alone does not describe the symlinked installation.
        (modules / '.yarn-state.yml').write_text('__metadata:\n  version: 1\n')

    def prepare(self):
        self.git('init', '-q')
        self.git('config', 'user.name', 'Review probe')
        self.git('config', 'user.email', 'probe@example.invalid')
        self.put(self.root, '.gitignore', 'node_modules/\n')
        self.put(self.root, 'package.json', '{"name":"review-1085","private":true,"type":"module"}')
        self.put(self.root, 'pnpm-lock.yaml', "lockfileVersion: '9.0'\nimporters: {}\n")
        self.put(self.root, 'src/shared.mjs', self.helper(0))
        self.put(self.root, 'src/other.mjs', self.helper(0, 100))
        for side, helper in [('left','shared'), ('right','other')]:
            self.put(self.root, f'src/{side}/one.mjs', f"export {{value}} from '../{helper}.mjs';\n")
            self.put(self.root, f'src/{side}/two.mjs', "export {value} from './one.mjs';\n")
        self.put(self.root, 'data.txt', '0')
        self.put(self.root, 'vitest.config.mjs', "export default {define:{__CONFIG__:'0'},test:{include:['test/*.test.mjs'],isolate:false,maxWorkers:2,fileParallelism:true}};\n")
        self.put(self.root, 'squeal.config.json', json.dumps(dict(
            baseline=dict(onStart='lookup-only'), coverage=dict(enabled=False),
            runner=dict(tierSize=20, backlogTierSize=200, hostIdleMinutes=1),
            stop=dict(waitMs=0, blockOnKnownFailures=False, requireFullSuite=False))))
        for i in range(200):
            # First three have a runtime-read dependency as well as static imports.
            extra = "expect(Number(fs.readFileSync('data.txt','utf8'))).toBe(0);" if i < 3 else ''
            text = ("import {it,expect} from 'vitest';import fs from 'node:fs';"
                    f"import {{value}} from '../src/{'left' if i < 100 else 'right'}/two.mjs';import {{extra}} from '../src/untracked.mjs';"
                    f"it('probe-{i:03}',async()=>{{await new Promise(r=>setTimeout(r,2));"
                    f"expect(value({i})+({i}<3?extra+__CONFIG__:0)).toBe(0);{extra}}});\n")
            self.put(self.root, f'test/t{i:03}.test.mjs', text)
        # untracked.mjs is intentionally not committed, then supplied separately
        # to each worktree before it starts. Its import must enter the key.
        self.git('add', '.')
        self.git('commit', '-qm', 'generated 200-file fixture')
        names = ['warm', 'reader', 'third'] + (['fourth','fifth','sixth'] if self.opt.case == 'D' else [])
        for name in names:
            at = self.scratch / name
            self.git('worktree', 'add', '-q', '--detach', str(at))
            self.install(at)
            self.put(at, 'src/untracked.mjs', 'export const extra=0;\n')
        self.install(self.root)
        self.put(self.root, 'src/untracked.mjs', 'export const extra=0;\n')
        baseline = self.truth(self.root, 'fixture-check')
        if any(v != 'pass' for v in baseline.values()):
            raise SetupError('generated fixture not all passing')
        warm = self.scratch / 'warm'
        # Warm the clone's observed-input sets at different test contents so
        # peer startup can know all reads, but cannot take these results.
        for path in (warm / 'test').iterdir():
            path.write_text(path.read_text()+'// warm-only\n')
        p = self.run(warm, 'run', '--all', '--wait', '45000', timeout=50)
        if p['code'] != 0:
            raise SetupError('runtime-input warmup failed')
        self.run(warm, 'stop')
        self.roots += [self.scratch / 'reader']
        if self.number % 2 or self.opt.stage == 'pilot':
            self.roots += [self.scratch / 'third']
        if self.opt.case == 'D':
            self.roots += [self.scratch / n for n in ['third','fourth','fifth','sixth'] if self.scratch / n not in self.roots]
        reader = self.roots[1]
        variant = self.variant
        if self.opt.case == 'D':
            self.put(reader, 'data.txt', '1')
        if variant == 1:
            self.put(reader, 'src/shared.mjs', self.helper(1))
        elif variant == 2:
            self.put(reader, 'src/untracked.mjs', 'export const extra=1;\n')
        elif variant == 3:
            p = reader / 'vitest.config.mjs'
            self.put(reader, 'vitest.config.mjs', p.read_text().replace("__CONFIG__:'0'", "__CONFIG__:'1'"))
        elif variant == 4:
            self.put(reader, 'node_modules/.yarn-state.yml', '__metadata:\n  version: 2\n')
        elif variant == 5:
            self.put(reader, 'data.txt', '1')
        elif variant == 7:
            self.git('switch', '-qc', 'alternate', root=reader)
            self.put(reader, 'src/shared.mjs', self.helper(1))
            self.git('commit', '-qam', 'alternate import', root=reader)
        if variant == 12:
            for root in self.roots:
                self.put(root, 'src/shared.mjs', self.helper(1))
        # Every state we deliberately enter has a real runner oracle, computed
        # before Squeal starts, including intermediate B and transient files.
        for root in self.roots:
            self.truth(root, 'initial')
            original = (root / 'src/shared.mjs').read_text()
            if variant in [6,10,12,13]:
                self.put(root, 'src/shared.mjs', self.helper(1))
                self.truth(root, 'intermediate-B')
                self.put(root, 'src/shared.mjs', self.helper(0))
                self.truth(root, 'return-A')
                self.put(root, 'src/shared.mjs', original)
            if variant == 10:
                self.put(root, 'src/other.mjs', self.helper(1,100))
                self.truth(root, 'other-helper-B')
                self.put(root, 'src/other.mjs', self.helper(0,100))
            if variant == 13:
                self.put(root, 'transient.txt', 'made and deleted\n')
                self.truth(root, 'transient')
                self.remove(root, 'transient.txt')
        for root in self.roots:
            self.run(root, 'start')
            self.until_listed(root)
        # No missing result may accidentally have come from the warmup.
        before = {root.name:self.snapshot(root) for root in self.roots}
        self.record('before-later-store', rows=before, keys=self.keys())
        wk = self.keys_for(self.root)
        rk = self.keys_for(reader)
        differences = [p for p in wk if p in rk and wk[p] != rk[p]]
        self.record('key-calibration', variant=variant, differences=differences,
                    writerKeyed=len(wk), readerKeyed=len(rk))
        if variant in [1,2,3,4,5,7] and not differences:
            raise SetupError('difference did not change any key')
        if variant == 0 and self.opt.case != 'D' and wk != rk:
            raise SetupError('equal worktrees have unequal keys')
        if variant == 9:
            # Public setting takes whole minutes. Do not invent a private
            # setting to shorten the rest case.
            before_hosts = self.runner_processes(reader)
            time.sleep(75)
            after_hosts = self.runner_processes(reader)
            self.record('rest-witness', root=reader.name, beforeHosts=before_hosts, afterHosts=after_hosts, sleepSeconds=75)
            if not before_hosts or after_hosts:
                raise SetupError('reader host closure was not proved without a daemon call')
        return before

    def runner_processes(self, root):
        found = []
        for entry in Path('/proc').iterdir():
            if not entry.name.isdecimal():
                continue
            try:
                if (entry/'cwd').resolve() != root:
                    continue
                cmd = (entry/'cmdline').read_bytes().decode().replace('\0',' ')
                if 'runner-host' in cmd:
                    found.append(dict(pid=int(entry.name), command=cmd))
            except (OSError, UnicodeError):
                continue
        return found

    def rest_hook(self):
        root = self.roots[1]
        before = self.sql("SELECT c.test_path,s.origin_kind,s.origin_worktree FROM known_states s JOIN worktrees w ON w.id=s.worktree_id JOIN checks c ON c.id=s.check_id WHERE w.root=? AND c.kind='file'",(str(root),))
        began = time.monotonic()
        self.hook(root, 'post-tool-batch', 'PostToolBatch', bracket=False)
        after = []
        end = began+45
        while time.monotonic() < end:
            after = self.sql("SELECT c.test_path,s.origin_kind,s.origin_worktree,s.validity FROM known_states s JOIN worktrees w ON w.id=s.worktree_id JOIN checks c ON c.id=s.check_id WHERE w.root=? AND c.kind='file'",(str(root),))
            if len(after)==200 and all(r['validity']=='current' for r in after):
                break
            time.sleep(.1)
        self.record('one-hook-after-rest', before=before, after=after, current=sum(r['validity']=='current' for r in after), ms=round((time.monotonic()-began)*1000), localRuns=self.sql('SELECT r.test_files FROM runs r JOIN worktrees w ON w.id=r.worktree_id WHERE w.root=?',(str(root),)))

    def daemon_pid(self):
        # fuser identifies only the daemon holding THIS scratch lifetime lock.
        lock = self.root / '.git/squeal/daemon-lifetime.lock'
        p = command(['fuser', lock], self.root, self.env)
        pids = [int(x) for x in p.get('stdout','').split() if x.isdecimal()]
        if len(pids) != 1:
            raise SetupError('cannot identify scratch daemon pid')
        pid = pids[0]
        process = Path(f'/proc/{pid}')
        argv = process.joinpath('cmdline').read_bytes().decode().split('\0')
        self.record('daemon-identity', pid=pid, argv=argv, lifetimeLock=str(lock))
        if (process.joinpath('exe').resolve() != self.binary
                or not any(a in ['--serve-live','--serve-live-inherited'] for a in argv)
                or str(self.root/'.git') not in argv):
            raise SetupError('pid is not scratch daemon')
        return pid

    def crash_after_store(self):
        delay = self.rand.uniform(0, 2.5)
        time.sleep(delay)
        pid = self.daemon_pid()
        self.record('crash-window-final', delay=delay, keys=self.keys(),
                    states=self.sql('SELECT worktree_id,count(*) n FROM known_states GROUP BY worktree_id'))
        self.record('sigkill', pid=pid)
        os.kill(pid, signal.SIGKILL)
        time.sleep(.1)
        for root in self.roots:
            self.run(root, 'start')

    def settle(self):
        began = time.monotonic()
        all_current = False
        end = began+self.opt.settle
        last = {}
        while time.monotonic() < end:
            for root in self.roots:
                rows = self.snapshot(root)
                last[root.name] = rows
            all_current = all(rows is not None and len(rows)==200 and all(r['state']=='current' for r in rows) for rows in last.values())
            if all_current:
                break
            time.sleep(.3)
        self.record('settled', allCurrent=all_current, ms=round((time.monotonic()-began)*1000), rows=last)
        # Allow delivery to consume the result, then sample twice for repeats.
        for _ in range(2):
            for root in self.roots:
                self.hook(root, 'post-tool-batch', 'PostToolBatch')
            time.sleep(.5)
        return all_current

    def execute(self):
        before = self.prepare()
        self.phase = 'later-store'
        # For B, no status/hook polling until the SIGKILL: they could refresh
        # the resting reader and erase the window being measured.
        threads = []
        if self.opt.case != 'B' and self.variant != 9:
            threads = [threading.Thread(target=f, daemon=True) for f in [self.poll, self.hooks]]
            for thread in threads:
                thread.start()
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            run = pool.submit(self.run, self.root, 'run', '--all', '--wait', '45000', timeout=50)
            if self.variant in [6,8,10,11,13]:
                time.sleep(self.rand.uniform(.05, .6))
                reader = self.roots[1]
                if self.variant == 6:
                    self.put(reader, 'src/shared.mjs', self.helper(1))
                elif self.variant == 8:
                    at = int(time.time()*1000)
                    p = self.run(reader, 'run', '--all', '--force', '--wait', '45000', timeout=50)
                    self.requests.append(dict(root=reader.name, at=at, forced=True, result=p))
                elif self.variant == 10:
                    self.put(self.root, 'src/other.mjs', self.helper(1,100))
                elif self.variant == 11:
                    at = int(time.time()*1000)
                    p = self.run(reader, 'run', '--all', '--wait', '45000', timeout=50)
                    self.requests.append(dict(root=reader.name, at=at, forced=False, result=p))
                else:
                    for root in [reader, self.root]:
                        self.put(root, 'src/shared.mjs', self.helper(1))
                    time.sleep(self.rand.uniform(0,6))
                    for root in [reader, self.root]:
                        self.put(root, 'src/shared.mjs', self.helper(0))
                        self.put(root, 'transient.txt', 'made and deleted\n')
                    time.sleep(self.rand.uniform(0,.3))
                    for root in [reader, self.root]:
                        self.remove(root, 'transient.txt')
            result = run.result()
        self.record('writer-run-ended', result=result)
        if self.variant == 9:
            self.rest_hook()
            threads = [threading.Thread(target=f, daemon=True) for f in [self.poll,self.hooks]]
            for thread in threads:
                thread.start()
        if self.opt.case == 'D':
            for root in [self.roots[1], self.root, self.roots[1]]:
                self.run(root, 'run', '--all', '--force', '--wait', '45000', timeout=50)
        if self.opt.case == 'B':
            # Prove the result was actually committed, and the receiving
            # worktree still lacks it, before killing the daemon.
            saved = self.sql('SELECT count(*) n FROM results r JOIN worktrees w ON w.id=r.worktree_id WHERE w.root=?', (str(self.root),))[0]['n']
            known = self.sql('SELECT count(*) n FROM known_states s JOIN worktrees w ON w.id=s.worktree_id WHERE w.root=?', (str(self.roots[1]),))[0]['n']
            self.record('crash-window', saved=saved, receiverKnown=known, rows=self.keys())
            if not saved:
                raise SetupError('nothing stored before crash')
            self.crash_after_store()
        for root in self.roots:
            self.hook(root, 'session-start', 'SessionStart')
        self.settle()
        if self.variant == 12:
            self.phase = 'fix'
            self.put(self.root, 'src/shared.mjs', self.helper(0))
            time.sleep(self.rand.uniform(0,6))
            for root in self.roots[1:]:
                self.put(root, 'src/shared.mjs', self.helper(0))
            self.settle()
        self.stop.set()
        for thread in threads:
            thread.join(30)
        if any(thread.is_alive() for thread in threads):
            raise SetupError('sampling thread still active; idle interval is unverified')
        idle = None
        if self.opt.case == 'D':
            pid = self.daemon_pid()
            def cpu():
                fields = Path(f'/proc/{pid}/stat').read_text().rsplit(')',1)[1].split()
                return (int(fields[11])+int(fields[12]))/os.sysconf('SC_CLK_TCK')
            def runs():
                return self.sql('SELECT count(*) n FROM runs')[0]['n']
            before_cpu, before_runs = cpu(), runs()
            time.sleep(30)
            idle = dict(seconds=30, cpuSeconds=cpu()-before_cpu, beforeRuns=before_runs, afterRuns=runs())
            self.record('idle-without-calls', **idle)
        final = {}
        wrong = []
        for root in self.roots:
            truth = self.truth(root, 'final')
            fingerprint = self.tree(root)
            rows = self.snapshot(root)
            current = {r['path']:r.get('verdict') for r in rows or [] if r['state']=='current'}
            matches = len([p for p,v in current.items() if truth.get(p)==v])
            waiting = [r['path'] for r in rows or [] if r['state']=='pending']
            self.record('final-open', root=root.name, waitingForQuietTime=waiting if self.variant in [6,10,12,13] and self.opt.settle<120 else [], otherOpen=[r for r in rows or [] if r['state']!='current'])
            final[root.name] = dict(truth=truth, current=current, correct=matches,
                                    unknown=200-len(current), tree=fingerprint)
            for sample in self.samples:
                if sample['root'] != root.name or sample['crossed']:
                    continue
                oracle = self.oracles[root.name].get(sample['tree'])
                if oracle is None:
                    self.record('unverified-intermediate-sample', root=root.name, tree=sample['tree'], t=sample['t'])
                    continue
                for path, verdict in sample['current'].items():
                    if oracle.get(path) != verdict:
                        wrong.append(dict(root=root.name, path=path, got=verdict,
                                          expected=oracle.get(path), t=sample['t']))
        counts = {}
        for packet in self.packets:
            for verdict, name in packet['told']:
                key = f"{packet['root']}:{verdict}:{name}"
                counts[key] = counts.get(key, 0)+1
        failure_before_own = []
        for packet in self.packets:
            if any(verdict=='FAIL' for verdict,_ in packet['told']):
                if packet.get('failureAbsentAfter'):
                    failure_before_own.append(packet)
        for request in self.requests:
            runs = self.sql('SELECT r.started_at,r.test_files FROM runs r JOIN worktrees w ON w.id=r.worktree_id WHERE w.root=? AND r.started_at>=?', (str(self.scratch/request['root']),request['at']))
            paths = set()
            for item in runs:
                for file in json.loads(item['test_files']):
                    paths.add(file.get('path') if isinstance(file,dict) else file)
            request['ranFilesAfterRequest'] = sorted(paths)
            request['all200Ran'] = len(paths)==200
        episodes = []
        if self.variant == 12:
            for root in self.roots:
                for verdict in ['FAIL','PASS']:
                    for i in range(3):
                        key = f'{root.name}:{verdict}:{i:03}'
                        number = counts.get(key,0)
                        episodes.append(dict(root=root.name, verdict=verdict, test=i, expected=1, observed=number, matches=number==1))
        sample_counts = dict(total=len(self.samples), crossed=sum(r['crossed'] for r in self.samples), unverified=sum(not r['crossed'] and r['tree'] not in self.oracles.get(r['root'],{}) for r in self.samples))
        summary = dict(round=self.number, version=self.opt.version, variant=self.variant,
                       case=self.opt.case, sampleCounts=sample_counts, final=final, requests=self.requests, idle=idle, failureBeforeOwn=failure_before_own, episodes=episodes, wrongCurrent=wrong, notifications=counts,
                       countMismatches=[p for p in self.packets if p['countMismatch']],
                       beforeCurrent={r:sum(f['state']=='current' for f in rows or []) for r,rows in before.items()},
                       runs=self.sql('SELECT w.root,r.test_files,r.end_state FROM runs r JOIN worktrees w ON w.id=r.worktree_id'),
                       completed=True)
        self.record('round-result', summary=summary)
        return summary

    def close(self):
        self.stop.set()
        for root in self.roots:
            self.run(root, 'stop', timeout=8)


def main():
    p = argparse.ArgumentParser()
    for arg in ['source','binary','version','out']:
        p.add_argument('--'+arg, required=True)
    p.add_argument('--case', choices=['A','B','D'], default='A')
    p.add_argument('--stage', default='count')
    p.add_argument('--shard', type=int, default=0)
    p.add_argument('--rounds', type=int, default=1)
    p.add_argument('--variant', type=int)
    p.add_argument('--settle', type=float, default=45)
    opt = p.parse_args()
    results = []
    for n in range(opt.rounds):
        trial = Trial(opt, opt.shard*opt.rounds+n)
        try:
            result = trial.execute()
        except Exception as e:
            trial.record('driver-error', error=repr(e))
            result = dict(round=trial.number, completed=False, error=repr(e))
        finally:
            trial.close()
        result = json.loads(json.dumps(result).replace(str(trial.scratch),'<scratch>').replace(str(trial.source),'<source>'))
        results.append(result)
        print(json.dumps({k:v for k,v in result.items() if k not in ['final','runs']}), flush=True)
    out = Path(opt.out)
    (out / 'summary.json').write_text(json.dumps(results).replace(str(trial.scratch),'<scratch>').replace(str(trial.source),'<source>'))
    return int(any(not r['completed'] or r.get('wrongCurrent') for r in results))


if __name__ == '__main__':
    raise SystemExit(main())
