import os, sys, time, pathlib, subprocess as sp, sqlite3, json, shutil, re, collections
P = pathlib.Path; HERE = P(os.environ['WORK']); BIN = P(os.environ['BINS']); STABLE = P(os.environ['STABLE'])
class World:
    def __init__(s, label, name):
        s.label = label; s.base = HERE/name; shutil.rmtree(s.base, ignore_errors=True); s.base.mkdir(parents=True)
        s.home = s.base/'h'; s.home.mkdir(); (s.home/'t').mkdir(); (s.home/'bin').mkdir(); s.rows = s.base/'rows'; s.rows.touch(); s.calls = s.base/'calls'; s.calls.touch()
        g = s.home/'bin/git'
        g.write_text('#!/bin/sh\necho "$(date +%%s.%%N) $1" >> %s\nexec /usr/bin/git "$@"\n' % s.calls); g.chmod(0o755)
        s.env = dict(HOME=str(s.home), TMPDIR=str(s.home/'t'), XDG_RUNTIME_DIR=str(s.home), PATH=str(s.home/'bin')+':'+os.environ['PATH'], PROBE_ROWS=str(s.rows),
            SQUEAL_RUNNER_HOST=str(P(os.environ['TREE'])/'plugins/claude-code/dist/cli/squeal.mjs'), GIT_AUTHOR_NAME='t', GIT_AUTHOR_EMAIL='t@example.org', GIT_COMMITTER_NAME='t', GIT_COMMITTER_EMAIL='t@example.org')
        if label == 'stable': s.env['NODE_OPTIONS'] = '--require=' + os.environ['HOOK']
    def cli(s, label=None):
        label = label or s.label
        return ['node', '--disable-warning=ExperimentalWarning', str(STABLE/'plugins/claude-code/dist/cli/squeal.mjs')] if label == 'stable' else [str(BIN/label)]
    def run(s, cwd, *a, ok=True, label=None, env={}):
        c = sp.run([*s.cli(label), *map(str, a)], cwd=cwd, env={**s.env, **env}, capture_output=True, text=True, timeout=200)
        if ok and c.returncode: raise Exception((s.label, a, c.returncode, c.stdout[-600:], c.stderr[-600:]))
        return c
    def popen(s, cwd, *a, env={}): return sp.Popen([*s.cli(), *map(str, a)], cwd=cwd, env={**s.env, **env}, stdout=sp.PIPE, stderr=sp.STDOUT, text=True)
    def git(s, cwd, *a): return sp.run(['/usr/bin/git', *map(str, a)], cwd=cwd, env=s.env, check=True, capture_output=True, text=True).stdout.strip()
    def q(s, root, sql, *a):
        store = P(s.git(root, 'rev-parse', '--path-format=absolute', '--git-common-dir'))/'squeal/store.sqlite'
        for _ in range(200):
            try:
                c = sqlite3.connect('file:%s?mode=ro' % store, uri=True, timeout=5)
                try: return c.execute(sql, a).fetchall()
                finally: c.close()
            except sqlite3.OperationalError as e: last = e; time.sleep(.05)
        raise last
    def current(s, root, tree):
        """{file: set of outcomes} that this worktree shows as current."""
        out = collections.defaultdict(set)
        for f, o in s.q(root, "SELECT c.test_path, s.outcome FROM known_states s JOIN checks c ON c.id=s.check_id JOIN worktrees w ON w.id=s.worktree_id WHERE s.validity='current' AND w.root=?", str(tree)): out[f].add(o)
        return dict(out)
    def stop(s, *trees):
        for t in trees: s.run(t, 'stop', ok=False)
