"""Black-box world for the review of beta.267. The truth of each step is known by construction."""
import json, os, re, shutil, sqlite3, subprocess as sp, sys, time, contextlib, signal
from pathlib import Path
PK = Path(os.environ['PACKAGES'])
T0 = time.monotonic()
bad = []
def log(*a): print(f'{time.monotonic()-T0:7.1f}', " ".join(map(str,a)), flush=True)
def check(ok, what, *more):
    log('OK   ' if ok else 'FAULT', what, *more)
    if not ok: bad.append(what)
    return ok
def end():
    log('RESULT', 'FAULTS' if bad else 'CLEAN', bad); sys.exit(1 if bad else 0)
GIT = '''#!/bin/sh
b='%s'
read -r mood < "$b/mood"
printf '%%s %%s %%s\\n' "$(date +%%s.%%N)" "$mood" "$*" >> "$b/git.log"
case $mood in fail) exit 1;; esac
exec /usr/bin/git "$@"
'''
SSH = '''#!/bin/sh
b='%s'
read -r mood < "$b/machine"
echo "$(date +%%s.%%N) $mood" >> "$b/ssh.log"
case $mood in refused) PATH="NODE22:$PATH"; export PATH;; lost) echo 'ssh: connect to host fake port 22: Connection refused' >&2; exit 255;; slow) sleep 4;; esac
HOME="$b/there"; export HOME; cd "$HOME"
for cmd; do :; done
case "$cmd" in *" runner-host "*)
  tree=$(printf '%%s' "$cmd" | tr -d "'" | sed -n 's/.* runner-host \\([^ ]*\\) .*/\\1/p')
  echo "tree $tree" >> "$HOME/../trees"
  [ ! -f "$HOME/../with-git" ] || [ -z "$tree" ] || [ -d "$tree/.git" ] || { /usr/bin/git init -q -b main "$tree"; /usr/bin/git -C "$tree" fetch -q "$b/w1" main; /usr/bin/git -C "$tree" update-ref refs/heads/main FETCH_HEAD; };;
esac
exec env GIT_CONFIG_NOSYSTEM=1 sh -c "$cmd"
'''
class World:
    def __init__(s, name, files, config, pools=None, trees=1, label='head'):
        s.b = Path(os.environ['RUNNER_TEMP']) / f'w-{name}-{label}'
        s.home = s.b / 'home'
        for d in (s.home / '.config/squeal', s.b / 'there', s.b / 'tmp', s.b / 'run'): d.mkdir(parents=True)
        (s.b / 'run').chmod(0o700)
        s.mood('ok'); s.machine('ok')
        for n, t in (('git', GIT), ('ssh', SSH)):
            f = s.home / n; f.write_text(t.replace('NODE22',str(Path(os.environ['N22']).parent)) % s.b); f.chmod(0o755)
        node = os.path.dirname(shutil.which('node'))
        who = {f'GIT_{a}_{b}': v for a in ('AUTHOR', 'COMMITTER') for b, v in (('NAME', 't'), ('EMAIL', 't@example.org'))}
        s.env = dict(who, HOME=str(s.home), PATH=f'{s.home}:{node}:/usr/bin:/bin', TMPDIR=str(s.b / 'tmp'), XDG_RUNTIME_DIR=str(s.b / 'run'),
                     LANG='C.UTF-8', GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1')
        s.use(label)
        r = s.b / 'w1'; r.mkdir(); s.trees = [r]
        (r / 'package.json').write_text(json.dumps(dict(name='x', private=True, type='module', engines=dict(node='>=22.19'))))
        (r / '.gitignore').write_text('node_modules/\nout/\n')
        (r / 'vitest.config.mjs').write_text('export default { test: { include: ["test/**/*.test.mjs"], maxWorkers: 3 } };\n')
        (r / 'squeal.config.json').write_text(json.dumps({'coverage':dict(enabled=False), **config}))
        for p, t in files.items(): s.put(p, t)
        (r/'node_modules').mkdir(); (r/'node_modules/vitest').symlink_to(Path.cwd()/'node_modules/vitest')
        (r/"node_modules/@vitest").symlink_to(Path.cwd()/"node_modules/@vitest")
        s.g('init', '-q', '-b', 'main'); s.g('add', '.'); s.g('commit', '-qm', 'first')
        sp.run(['cp', '-al', r / 'node_modules', s.b / 'there/node_modules'], check=True)
        for i in range(1, trees):
            t = s.b / f'w{i+1}'; s.g('worktree', 'add', '-q', '-b', t.name, t); s.trees.append(t)
            sp.run(['cp', '-al', r / 'node_modules', t / 'node_modules'], check=True)
        if pools is not None:
            lane = dict(target='fake', runners=['vitest'], lanes='all', start='eager', planning='remote', environmentMode='remote-key', whenLost='not-run', diskCheck=dict(enabled=False))
            lane.update(pools)
            lane = {k: v for k, v in lane.items() if v is not None}
            (s.home / '.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(r): lane})))
        s.state = r / '.git/squeal'
        time.sleep(2.2)
    def use(s, label):
        s.label = label; s.bin = str(PK / label)
        if label=='stable':
            for k in ('SQUEAL_RUNNER_HOST','SQUEAL_CI_DIST'): s.env.pop(k,None)
            return
        root=Path(os.environ['TMPDIR'])/'prev' if label.startswith('base') else Path.cwd()
        s.env.update(SQUEAL_RUNNER_HOST=str(root/'plugins/claude-code/dist/cli/squeal.mjs'),SQUEAL_CI_DIST=str(root/'plugins/claude-code/dist'))
    def mood(s, m): (s.b / 'mood.new').write_text(m + '\n'); (s.b / 'mood.new').rename(s.b / 'mood')
    def machine(s, m): (s.b / 'machine.new').write_text(m + '\n'); (s.b / 'machine.new').rename(s.b / 'machine')
    def put(s, p, t, w=0):
        f = s.trees[w] / p; f.parent.mkdir(parents=True, exist_ok=True); f.write_text(t)
    def g(s, *a, w=0):
        p = sp.run(['/usr/bin/git', *map(str, a)], cwd=s.trees[w], env=s.env, capture_output=True, text=True); assert p.returncode == 0, (a, p.stderr); return p.stdout.strip()
    def sq(s, *a, w=0, wait=120):
        t = time.monotonic()
        p = sp.run([s.bin, *map(str, a)], cwd=s.trees[w], env=s.env, capture_output=True, text=True, timeout=wait)
        return p.returncode, p.stdout, p.stderr, time.monotonic() - t
    def named(s, *paths, wait=None, w=0):
        """(exit code, {file: state}, the selection)"""
        c, o, e, t = s.sq('status', *(['--wait', str(wait)] if wait else []), '--json', *paths, w=w)
        try: j = json.loads(o)
        except ValueError: return c, {}, dict(raw=o[-300:] + e[-300:], took=t)
        x = j.get('wait') or j.get('selection') or j.get('named') or {}
        st = {}
        for f in x.get('testFiles', []):
            if isinstance(f, dict): st[(f.get('testFile') or f).get('path')] = f.get('state')
        return c, st, dict(result=x.get('result'), reason=x.get('reason'), waitsFor=x.get('waitsFor'), complete=x.get('complete'), unseen=x.get('unseen'), outcome=x.get('outcome'), took=round(t, 2), fail=x.get('verdict', {}).get('failures') if isinstance(x.get('verdict'), dict) else None)
    def q(s, sql, *a):
        for _ in range(50):
            try:
                with contextlib.closing(sqlite3.connect(f'file:{s.state}/store.sqlite?mode=ro', uri=True, timeout=5)) as db: return db.execute(sql, a).fetchall()
            except sqlite3.OperationalError: time.sleep(.1)
        return []
    def id(s, w=0): return s.q('select id from worktrees where root=?', str(s.trees[w]))[0][0]
    def marked(s, w=0): return bool(s.q('select 1 from meta where key=?', 'dev.withdrawn.' + s.id(w)))
    def store(s, w=0):
        """What the store calls current, by file, the mark applied. Asks no daemon."""
        if s.marked(w): return {}
        out = {}
        for p, o, v in s.q("select c.test_path,s.outcome,s.validity from known_states s join checks c on c.id=s.check_id where s.worktree_id=? and c.kind in ('test','file')", s.id(w)):
            if v == 'current': out[p] = 'fail' if o == 'fail' or out.get(p) == 'fail' else o
            else: out.setdefault(p, v)
        return out
    def runs(s, since=0, w=None):
        """How often each file ran, from the runs that are kept."""
        out = {}
        for wt, sel, at in s.q('select worktree_id,test_files,started_at from runs where started_at>=?', since):
            if w is not None and wt != s.id(w): continue
            for f in json.loads(sel):
                f = f.get('testFile', f) if isinstance(f, dict) else f
                p = f['path'] if isinstance(f, dict) else str(f); out[p] = out.get(p, 0) + 1
        return out
    def until(s, want, limit=60, w=0, every=.1):
        """Seconds until the store says so without any request."""
        t = time.monotonic()
        while time.monotonic() - t < limit:
            x = s.store(w)
            if all(x.get(k) == v for k, v in want.items()): return round(time.monotonic() - t, 1)
            time.sleep(every)
        return None
    def start(s, w=0):
        r = s.sq('start', w=w); log('start', s.label, 'w%d' % (w + 1), 'code', r[0], f'{r[3]:.1f}s', (r[1] + r[2]).strip()[-300:].replace('\n', ' | ')); return r
    def looks(s, since):
        """Full looks at the tree by the daemon since then: its git status calls."""
        out = []
        for l in (s.b / 'git.log').read_text().splitlines():
            at, mood, cmd = l.split(' ', 2)
            if float(at) >= since and ' status ' in f' {cmd} ': out.append((round(float(at) - since, 1), mood))
        return out
    def dump(s):
        for f in sorted((s.state / 'logs').glob('*'))[-3:] if (s.state / 'logs').exists() else []:
            log('LOG', f.name); print(f.read_text(errors='replace')[-3000:])
T = "import {it,expect} from 'vitest'; import {readFileSync,readdirSync} from 'node:fs';\n"
def reads(mod, n=1): return T + f"import {{v}} from '../src/{mod}.mjs'; it('v',()=>expect(v).toBe({n}));\n"
CFG = T + "it('cfg',()=>expect(readFileSync('.git/config','utf8')).not.toContain('bad'));\n"
LIST = T + "it('list',()=>expect(readdirSync('data').length).toBe(1));\n"

import uuid, traceback
class Session:
 def __init__(self,s,i): self.s=s; self.i=i;self.session=str(uuid.uuid4())
 def hook(self,first=False):
  s=self.s;r=s.trees[self.i];ev,h=('SessionStart','session-start') if first else ('PostToolBatch','post-tool-batch');data=dict(cwd=str(r),session_id=self.session,hook_event_name=ev,permission_mode='default')
  if first:data['source']='startup'
  else:data['tool_calls']=[dict(tool_name='Read',tool_input=dict(file_path=str(r/'src/value.mjs')),tool_use_id=str(uuid.uuid4()),tool_output='ok',tool_output_error=False)]
  p=sp.run([s.bin,'hook','claude-code',h],env=dict(s.env,CLAUDE_PROJECT_DIR=str(r)),cwd=r,input=json.dumps(data),text=True,capture_output=True,timeout=12)
  try:msg=json.loads(p.stdout)['hookSpecificOutput']['additionalContext']
  except:msg=(p.stdout+p.stderr).strip()
  if msg:log('HOOK',self.i,ev,json.dumps(msg)[:1300])
  return msg
