"""Hold first look while another status reads. Release one second after it answers."""
import json
from pathlib import Path
import shlex
import subprocess
import time
import traceback

from probe import Fixture, OUT, PHASE, ROWS, save, stale_pass


def force(f, n):
    f.edit(False, f'forced-{n}-good')
    f.seed()
    f.stop()
    f.edit(True, f'forced-{n}-bad')
    folder = f.dir / 'fixed-release-git'
    folder.mkdir(exist_ok=True)
    armed, held = folder / 'armed', folder / 'held'
    held.unlink(missing_ok=True)
    armed.write_text('')
    script = folder / 'git'
    script.write_text('#!/bin/sh\ncase " $* " in *" ls-files "*)\n' +
                      f'if [ -e {shlex.quote(str(armed))} ]; then\n' +
                      f': >{shlex.quote(str(held))}\n' +
                      f'while [ -e {shlex.quote(str(armed))} ]; do /bin/sleep .01; done\nfi ;;\nesac\n' +
                      'exec /usr/bin/git "$@"\n')
    script.chmod(0o755)
    env = dict(f.env, PATH=str(folder)+':'+f.env['PATH'])
    began = time.monotonic()
    child = subprocess.Popen([f.bin, 'start'], cwd=f.active, env=env, text=True,
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        by = time.monotonic() + 30
        while not held.exists() and time.monotonic() < by:
            time.sleep(.005)
        if not held.exists():
            raise RuntimeError('first ls-files was not reached')
        before = f.snapshot()
        first = f.cli('status')
        answered = time.monotonic()
        time.sleep(1)
        armed.unlink(missing_ok=True)
        opened = time.monotonic()
        out, err = child.communicate(timeout=30)
        start = dict(args=[str(f.bin), 'start'], code=child.returncode, out=out, err=err, seconds=time.monotonic()-began)
        after = [f.cli('status') for _ in range(3)]
        snap = f.snapshot()
        counter = f.counts()
        plain = f.plain()
        save(dict(type='forced', side=f.side, round=n, start=start, first=first, after=after,
                  before=before, snapshot=snap, executions_before_plain=counter, plain=plain,
                  oracle_ok=plain['valid'] and len(plain['failed']) == 5,
                  release_after_answer=opened-answered, wrong_current=stale_pass(first),
                  after_wrong=stale_pass(start) or any(stale_pass(r) for r in after)))
    finally:
        armed.unlink(missing_ok=True)
        if child.poll() is None:
            child.communicate(timeout=30)
        f.stop()


fixtures = []
try:
    fixtures = [Fixture(side) for side in ['base', 'head']]
    for n in range(2 if PHASE == 'forced-pilot' else 6):
        for f in fixtures:
            try:
                force(f, n)
            except Exception as e:
                save(dict(type='error', side=f.side, round=n, error=str(e), error_trace=traceback.format_exc()))
finally:
    for f in fixtures:
        f.close()
rows = [r for r in ROWS if r['type'] == 'forced']
errors = [r for r in ROWS if r['type'] == 'error']
expected = 2 * (2 if PHASE == 'forced-pilot' else 6)
summary = dict(type='forced-comparison', expected=expected, observed=len(rows), errors=len(errors),
               base_wrong=sum(r['wrong_current'] for r in rows if r['side'] == 'base'),
               head_wrong=sum(r['wrong_current'] or r['after_wrong'] for r in rows if r['side'] == 'head'),
               bad_oracles=sum(not r['oracle_ok'] for r in rows))
summary['match'] = len(rows) == expected and not errors and summary['base_wrong'] > 0 and not summary['head_wrong'] and not summary['bad_oracles']
save(summary)
(OUT / 'summary.json').write_text(json.dumps(summary, indent=2))
raise SystemExit(0 if summary['match'] else 1)
