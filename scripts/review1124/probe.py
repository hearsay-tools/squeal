"""Independent, seeded recovery review. Product executables are unmodified.
All fixture paths and HOME directories belong to this short-lived CI job.
"""
import concurrent.futures as cf
import hashlib
import json
import os
from pathlib import Path
import random
import resource
import shutil
import signal
import sqlite3
import subprocess as sp
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parents[2]
BINS = Path(os.environ['TMPDIR']) / ('review1124-bins')
OUT = Path(os.environ['TMPDIR']) / ('review1124-out')
SQL = (HERE / 'test/contracts/store/schema.sql').read_text()
SECTIONS = {name: SQL.split('-- database: ' + name + '\n')[1].split('-- database: ')[0]
            for name in ['store.sqlite', 'code.sqlite', 'lint.sqlite']}
COMMANDS = {'head': [str(BINS / 'head')], 'base': [str(BINS / 'base')],
            'stable': [shutil.which('node'), os.environ['PROBE_STABLE']]}

def emit(**row):
    print(json.dumps(row, separators=(',', ':'), sort_keys=True), flush=True)

def command(args, cwd, env=None, timeout=12, stdin=None):
    t = time.monotonic()
    try:
        r = sp.run(args, cwd=cwd, env=env, input=stdin, text=True,
                   stdout=sp.PIPE, stderr=sp.PIPE, timeout=timeout)
        return {'rc': r.returncode, 'ms': round((time.monotonic()-t)*1000, 3),
                'out': r.stdout[-1600:], 'err': r.stderr[-1600:]}
    except sp.TimeoutExpired as e:
        return {'rc': 'timeout', 'ms': round((time.monotonic()-t)*1000, 3),
                'out': str(e.stdout)[-800:], 'err': str(e.stderr)[-800:]}

class Fixture:
    def __init__(self, path=None):
        self.home = Path(tempfile.mkdtemp(prefix='r1124-', dir=path))
        self.root = self.home / 'r'
        self.root.mkdir()
        self.env = {'PATH': os.environ['PATH'], 'HOME': str(self.home),
                    'TMPDIR': str(self.home), 'XDG_RUNTIME_DIR': str(self.home),
                    'XDG_CONFIG_HOME': str(self.home / 'config'),
                    'GIT_NO_REPLACE_OBJECTS': '1'}
        sp.run(['git', 'init', '-q', str(self.root)], check=True)
        (self.root / 'squeal.config.json').write_text('{}')
        self.store = self.root / '.git/squeal'
        self.store.mkdir(mode=0o700)
        self.held = []

    def db(self, name='store.sqlite'):
        return sqlite3.connect(self.store/name, timeout=0)

    def seed(self, rng=None):
        for name, sql in SECTIONS.items():
            db = self.db(name)
            db.executescript(sql)
            db.execute('PRAGMA journal_mode=WAL')
            count=64 if rng is None else rng.randrange(32,160)
            values=[(f'probe.{i}', f'{i:04d}:'+('x'*2048 if rng is None else rng.randbytes(rng.randrange(1,8192)).hex())) for i in range(count)]
            db.executemany('INSERT INTO meta VALUES (?,?)',values)
            db.execute("INSERT INTO meta VALUES ('store.full-check',?)", (str(int(time.time()*1000)),))
            db.commit()
            db.close()

    def run(self, version, *args, timeout=12):
        return command(COMMANDS[version]+list(args), self.root, self.env, timeout)

    def snapshot(self):
        return {p.name: p.read_bytes() for p in self.store.iterdir()
                if p.is_file() and ('.sqlite' in p.name)}

    def restore(self, snap):
        for p in self.store.iterdir():
            if p.is_file():
                p.unlink()
        for name, data in snap.items():
            (self.store/name).write_bytes(data)

    def archives(self):
        return sorted(p.name for p in self.store.iterdir() if '.corrupt-' in p.name)

    def close(self, version=None):
        for db in self.held:
            db.close()
        if version:
            self.run(version, 'stop', timeout=6)
        shutil.rmtree(self.home)

def oracle(f):
    """Python's separately packaged SQLite on a copied set, never the source."""
    with tempfile.TemporaryDirectory(prefix='r1124-oracle-') as tmp:
        for p in f.store.iterdir():
            if p.is_file() and p.name.startswith('store.sqlite'):
                shutil.copyfile(p, Path(tmp)/p.name)
        path = Path(tmp)/'store.sqlite'
        if not path.exists():
            return {'state': 'missing'}
        db = None
        try:
            db = sqlite3.connect(path)
            result = [r[0] for r in db.execute('PRAGMA integrity_check')]
            return {'state': 'ok' if result == ['ok'] else 'damage', 'rows': result[:10],
                    'sqlite': sqlite3.sqlite_version}
        except sqlite3.Error as e:
            return {'state': 'damage', 'error': str(e),
                    'code': getattr(e, 'sqlite_errorcode', None), 'sqlite': sqlite3.sqlite_version}
        finally:
            if db is not None:
                db.close()

def hash_files(f):
    return {p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in f.store.iterdir() if p.is_file() and '.sqlite' in p.name}
