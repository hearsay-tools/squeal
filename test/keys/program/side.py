"""One program (stable or Rust) in one small project of its own, started as from
a person's shell, and what its store holds afterwards."""
import contextlib
import json
import os
import shutil
import sqlite3
import subprocess
import time
from pathlib import Path

WAIT = '60000'
OFF = {'coverage': {'enabled': False}, 'complexity': {'enabled': False}, 'baseline': {'onStart': 'lookup-only'}}


def write(root, files):
    """Each text to its path; None takes the file away."""
    for path, text in files.items():
        file = root / path
        if text is None:
            file.unlink(missing_ok=True)
            continue
        file.parent.mkdir(parents=True, exist_ok=True)
        # At once: a daemon that looks meanwhile must not find it empty.
        new = root.parent / 'put'
        new.write_text(text)
        new.replace(file)

# In a list: a name that was looked for and is not there.
ABSENT = 'not there'


def flat(at, value, into):
    """`value` by path, with the JSON some fields hold as text."""
    if isinstance(value, str) and value[:1] in ('{', '['):
        with contextlib.suppress(ValueError):
            value = json.loads(value)
    if isinstance(value, dict):
        for name, inner in value.items():
            flat(f'{at} {name}', inner, into)
    elif at.endswith(' files') and isinstance(value, list):
        into |= {f'{at} has {path}': text or ABSENT for path, text in value}
    else:
        into[at] = value


class Side:
    """`place` is the same for both programs, one after the other: a key may hold a path."""

    def __init__(self, name, command, place, files, config, shell, links=None, beside=None, ignored=''):
        """`links`: path in the project to its target. `beside`: files outside of the project, below `place`."""
        shutil.rmtree(place, ignore_errors=True)
        self.name, self.command, self.root, self.log = name, command, place / 'worktree', []
        self.place = place
        (place / 'home').mkdir(parents=True)
        (place / 'tmp').mkdir()
        self.root.mkdir()
        self.bare = dict(HOME=str(place / 'home'), TMPDIR=str(place / 'tmp'), XDG_RUNTIME_DIR=str(place / 'home'),
                         PATH=os.environ['PATH'])
        self.keys = {}
        self.shell = self.bare | shell
        write(self.root, files | {'squeal.config.json': json.dumps(OFF | config)})
        write(place, beside or {})
        for path, to in (links or {}).items():
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).symlink_to(to)
        if '.git' not in files:
            self.do(['git', 'init', '-qb', 'main'], self.bare)
            (self.root / '.git/info/exclude').write_text(ignored)
            self.do(['git', 'add', '-A'], self.bare)
            who = ['-c', 'user.name=validity', '-c', 'user.email=validity@example.com']
            self.do(['git', *who, 'commit', '-qm', 'case'], self.bare)

    def do(self, args, env):
        out = subprocess.run(args, cwd=self.root, env=env, text=True, capture_output=True, timeout=150)
        self.log.append(f'{self.name} {" ".join(args[-5:])[-120:]} -> {out.returncode}: {(out.stdout + out.stderr).strip()[-700:]}')
        return out.returncode

    def cli(self, *args, env=None):
        return self.do([*self.command, *args], self.shell if env is None else env)

    def status(self, tests, env=None):
        return self.cli('status', '--wait', WAIT, *tests, env=env)

    def rows(self, query, change=False):
        file = self.root / '.git/squeal/store.sqlite'
        if not file.is_file():
            return []
        mode = 'rw' if change else 'ro'
        with contextlib.closing(sqlite3.connect(f'{file.as_uri()}?mode={mode}', uri=True, timeout=5)) as db, db:
            db.row_factory = sqlite3.Row
            if not db.execute("SELECT 1 FROM sqlite_master WHERE name='worktree_environment_hashes'").fetchone():
                return []  # The daemon still makes the store.
            return [dict(row) for row in db.execute(query)]

    def facts(self):
        """What a decision reads, by a name that tells what differs."""
        found = {}
        for r in self.rows('''SELECT k.project || ':' || k.path file, k.key, k.pending, f.closure_paths, f.complete
                FROM test_file_keys k LEFT JOIN test_files f USING (project, path)'''):
            found[f'{r["file"]} key'] = r['key']
            found[f'{r["file"]} waits'] = r['pending']
            found[f'{r["file"]} list complete'] = r['complete']
            for path in json.loads(r['closure_paths'] or '[]'):
                found[f'{r["file"]} list has {path}'] = True if os.path.lexists(self.root / path) else ABSENT
        for r in self.rows('''SELECT c.*, s.outcome, s.validity, s.fingerprint, r.outcome stored, r.fingerprint print
                FROM known_states s JOIN checks c ON c.id = s.check_id
                LEFT JOIN test_file_keys k ON k.project = c.project AND k.path = c.test_path
                LEFT JOIN results r ON r.check_id = c.id AND r.key = k.key'''):
            check = f'{r["project"]}:{r["test_path"]} {r["kind"]} "{r["full_name"]}"'
            found[f'{check} state'] = [r['outcome'], r['validity'], r['fingerprint']]
            found[f'{check} stored'] = [r['stored'], r['print']]
        for r in self.rows('''SELECT w.project, e.descriptor FROM worktree_environment_hashes w
                JOIN environments e USING (hash)'''):
            flat(f'environment {r["project"]}', r['descriptor'], found)
        return found

    def settled(self):
        """The facts once nothing moves: a list may be completed after the answer."""
        end, last, since = time.monotonic() + 30, None, 0
        while time.monotonic() < end:
            now = self.facts()
            if now != last:
                last, since = now, time.monotonic()
            waits = any(v for k, v in now.items() if k.endswith(' waits'))
            if not waits and time.monotonic() - since > 1.5:
                break
            time.sleep(.1)
        return last

    def moved(self):
        """The settled facts. The keys of the programs differ, but they have to move at the same steps."""
        found = self.settled()
        for name in [k for k in found if k.endswith(' key')]:
            key, before = found[name], self.keys.get(name)
            found[name] = 'none' if key is None else 'as before' if key == before else 'new'
            self.keys[name] = key
        return found

    def stop(self):
        self.cli('stop', env=self.bare)
