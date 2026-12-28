#!/usr/bin/env python3
"""long.py: the benchmark's project with N test files, one binary, with and without a first part beside a kept listing.

Blocks of edits by turns (off on on off ...), each with a new daemon on the same store. An edit is
followed until all its tests have a result and nothing runs. Processor time is the machine's, without
what this script and its calls used."""
import argparse, json, os, re, resource, statistics as st, subprocess, time
from pathlib import Path
from probe import Trial, SetupError, command

FLAG = Path('/tmp/long-listing')
now = time.monotonic
def machine():
    x = list(map(int, open('/proc/stat').readline().split()[1:9])); own = 0
    for who in (resource.RUSAGE_SELF, resource.RUSAGE_CHILDREN):
        r = resource.getrusage(who); own += r.ru_utime + r.ru_stime
    return (sum(x) - x[3] - x[4] - x[7]) / 100 - own

class Long(Trial):
    def prepare(self):
        p = command(['node', self.source / 'bench/gen-project.mjs', self.root, self.opt.files], self.source, self.env)
        if p['code'] != 0: raise SetupError(str(p))
        self.git('init', '-q'); self.git('config', 'user.name', 'probe'); self.git('config', 'user.email', 'probe@example.invalid')
        (self.root / '.gitignore').write_text('node_modules\nnode_modules/\n')
        (self.root / 'node_modules').symlink_to(self.source / 'node_modules', target_is_directory=True)
        self.git('add', '.'); self.git('commit', '-qm', 'project')
        self.begin(10**9); self.run('run', '--all', '--wait', '120000', timeout=130); self.settled(900)
        self.run('stop')
    def begin(self, long):
        FLAG.write_text(str(long)); self.hook('session-start', 'SessionStart'); self.run('start'); self.settled(120); time.sleep(8)
    def look(self):
        try: j = json.loads(self.run('status', '--json', timeout=20, log=False)['stdout'])
        except ValueError: return False
        c = j.get('testFileCounts') or {}; ph = j.get('testFilesByPhase') or {}
        self.last = dict(counts=c, phases=ph, listed=j.get('testFilesListed'))
        return bool(j.get('testFilesListed')) and not c.get('pending') and not c.get('unknown') and not ph.get('running') and not ph.get('queued') and c.get('current', 1) > 0
    def settled(self, seconds):
        end = now() + seconds; quiet = None
        while now() < end:
            if self.look():
                quiet = quiet or now()
                if now() - quiet > 1.5: return quiet
            else: quiet = None
            time.sleep(.3)
        self.record('not-settled', last=self.last); return None
    def edit(self, kind, file, old, new, names, word, side):
        f = self.root / file; text = f.read_text(); assert text.count(old) == 1, (file, old)
        c = machine(); t = now(); f.write_text(text.replace(old, new)); told = None
        while now() - t < 60 and told is None:
            out = self.hook_text(self.hook('post-tool-batch', 'PostToolBatch')['stdout'])
            if any(re.match(rf'\s*{word}\b', l) and any(n in l for n in names) for l in out.splitlines()): told = now() - t
            else: time.sleep(.1)
        done = self.settled(240)
        row = dict(files=self.opt.files, side=side, kind=kind, word=word, told=told and round(told, 3), settled=done and round(done - t, 2), cpu=round(machine() - c, 2))
        self.results.append(row); print(json.dumps(row), flush=True); time.sleep(1)
    def measure(self):
        self.prepare(); n = self.opt.files
        for block, side in enumerate(self.opt.order.split(',')):
            self.begin(dict(off=10**9, on=0)[side])
            for k in range(self.opt.edits):
                i = (block * 7 + k) % (n // 25) * 25; leaf = i + 24
                for kind, m, names in (('small', leaf, [f'm{leaf}.test.ts']), ('shared', i, [f'm{x}.test.ts' for x in range(i, i + 25)])):
                    a, b = f'+ core({m}) + {m};', f'+ core({m}) + {m} + 1;'
                    self.edit(kind, f'src/m{m}.ts', a, b, names, 'FAIL', side); self.edit(kind, f'src/m{m}.ts', b, a, names, 'PASS', side)
            every = [f'm{x}.test.ts' for x in range(n)]
            self.edit('all', 'src/core.ts', 'return n % 7;', 'return (n % 7) + 1;', every, 'FAIL', side); self.edit('all', 'src/core.ts', 'return (n % 7) + 1;', 'return n % 7;', every, 'PASS', side)
            self.run('stop'); (self.out / 'long.json').write_text(json.dumps(self.results))
        for kind in ('small', 'shared', 'all'):
            for side in ('off', 'on'):
                r = [x for x in self.results if x['kind'] == kind and x['side'] == side]
                mid = lambda k: round(st.median([x[k] for x in r if x[k] is not None] or [0]), 3)
                print(f"{n:5} {kind:7}{side:4} n={len(r):3} told {mid('told')} settled {mid('settled')} cpu {mid('cpu')} missed {sum(x['told'] is None for x in r)}")

p = argparse.ArgumentParser(); p.add_argument('--source'); p.add_argument('--binary'); p.add_argument('--out'); p.add_argument('--files', type=int); p.add_argument('--edits', type=int, default=4); p.add_argument('--order')
o = p.parse_args(); o.version = 'x'; o.shard = 0; o.kill_window_ms = 0
t = Long(o)
try: t.measure()
finally:
    t.run('stop'); logs = t.root / '.git/squeal/logs'
    subprocess.run(['cp', '-r', str(logs), str(t.out / 'logs')])
