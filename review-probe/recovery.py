"""Discriminate dead clone owners from leaked permits in the seven raw rows."""
import json
import os
from pathlib import Path
import signal
import traceback
from probe import Scene

out = Path('logs/recovery.jsonl')
out.parent.mkdir(exist_ok=True)
for variant in ['head', 'base']:
    for seed in [3003, 9009, 2013, 1023, 8019, 5016, 11022]:
        s = Scene(variant, 6, seed, mixed=False)
        row = dict(variant=variant, seed=seed)
        try:
            s.submit(s.roots[0], 'start')
            assert s.until(lambda: bool(s.starts(s.roots[0])))
            for root in s.roots[1:]:
                s.submit(root, 'start')
            s.until(lambda: False, seconds=.8)
            s.write(s.roots[-1], 1)
            pid = s.holder()
            assert pid is not None
            row['killed_daemon'] = pid
            os.kill(pid, signal.SIGKILL)
            s.release()
            row['surviving_repository_progresses'] = s.until(lambda: bool(s.starts(s.roots[1])))
            before = len(s.events)
            # Only ordinary starts to restore the registrations whose owner
            # was killed. No run, retry, force, lock removal or store edit.
            for root in s.roots:
                if root != s.roots[1]:
                    s.submit(root, 'start')
            row['all_worktrees_started'] = s.until(lambda: all(s.starts(r) for r in s.roots) and not s.active, seconds=45)
            row['waiting_edit_seen'] = any(e['root'] == s.roots[-1].name and e['version'] == 1 for e in s.starts())
            row['events'] = s.events
            row['after_restarts'] = s.events[before:]
            row['overlaps'] = s.overlaps
        except Exception:
            row['probe_error'] = traceback.format_exc()
        finally:
            s.close()
            row['command_errors'] = s.errors
        text = json.dumps(row)
        with out.open('a') as f:
            f.write(text + '\n')
        print(text, flush=True)
