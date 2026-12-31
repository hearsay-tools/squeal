import contextlib, hashlib, json, os, random, re, shutil, signal, sqlite3, subprocess as sp, sys, threading, time, traceback
from pathlib import Path
mode, work = sys.argv[1], Path(sys.argv[2]).resolve()
variants = [(a.split('=', 1)[0], json.loads(a.split('=', 1)[1])) for a in sys.argv[3:]]
now = time.monotonic
out = threading.Lock()
def say(*a):
    with out: print(*a, flush=True)
def blob(p):
    b = p.read_bytes(); return hashlib.sha1(b'blob %d\0' % len(b) + b).hexdigest()
BIN = '''#!/usr/bin/env node
import { appendFileSync, existsSync, writeFileSync, rmSync } from "node:fs";
const a = process.argv.slice(2);
const kind = a.includes("--print-config") ? "config" : a.includes("--debug") ? "debug" : "lint";
const names = a.includes("--") ? a.slice(a.indexOf("--") + 1) : [];
const say = (v) => appendFileSync(HOLD + "/log", JSON.stringify(v) + "\\n");
const nap = () => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 5);
say({ pid: process.pid, at: Date.now(), kind: process.env.FRESH ? "fresh" : kind, names });
if (kind === "config" && existsSync(HOLD + "/armc")) { rmSync(HOLD + "/armc"); writeFileSync(HOLD + "/startedc", ""); while (!existsSync(HOLD + "/goc")) nap(); }
const armed = kind === "lint" && !process.env.FRESH && existsSync(HOLD + "/arm");
if (armed) { rmSync(HOLD + "/arm"); writeFileSync(HOLD + "/started", ""); while (!existsSync(HOLD + "/go")) nap(); }
process.on("exit", (code) => {
  if (armed) { writeFileSync(HOLD + "/ran", ""); while (!existsSync(HOLD + "/end")) nap(); }
  say({ pid: process.pid, end: Date.now(), code });
});
await import("../dist/cli.js");
'''
PLUGIN = '''import { readFileSync, statSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { v as st } from './lib/static.mjs';
import { v as linked } from 'linkedpkg';
const require = createRequire(import.meta.url);
const req = require('./lib/req.cjs').v;
const json = require('./lib/table.json').v;
const nap = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
nap(SLOW);
const dyn = (await import('./lib/dyn.mjs')).v;
const prom = (await readFile('data/prom.txt', 'utf8')).trim();
nap(SLOW);
const text = (p) => readFileSync(p, 'utf8').trim();
export default { meta: { name: 'local' }, rules: { d: { create: (c) => ({ Program(node) {
  nap(EACH);
  const seen = { own: c.sourceCode.text.split('\\n')[0], st, linked, req, json, dyn, prom, sync: text('data/sync.txt') EXTRA };
  if (c.filename.endsWith('5.js')) seen.late = text('data/late.txt');
  c.report({ node, message: JSON.stringify(seen) });
} }) } } };
'''
ROOTCFG = lambda n=0, on=True: json.dumps({'extends': ['./base.json'], 'jsPlugins': ['./local.mjs'], 'ignorePatterns': ['src/gen*'], 'rules': {'local/d': 'error', 'no-debugger': 'error' if on else 'off', 'max-lines': ['off', {'max': 100 + n}]}})
BASECFG = lambda on=True: json.dumps({'rules': {'no-empty': 'error' if on else 'off'}})
NESTED = lambda on=True: json.dumps({'rules': {'no-debugger': 'error' if on else 'off'}})
src = lambda tag: f'// {tag}\ndebugger;\nif (globalThis.x) {{}}\n'
def run(c, env, *a, ok=True, timeout=120):
    p = sp.run([str(x) for x in a], cwd=c, env=env, capture_output=True, text=True, timeout=timeout)
    if ok and p.returncode: raise RuntimeError(f'{a} {p.returncode} {p.stdout[-400:]} {p.stderr[-600:]}')
    return p.stdout
class Tree:
    def __init__(s, name, cli, slow=0, each=0, extra='', files=6, plugin=None, more={}, second=False):
        s.loose = False; s.name, s.cli, s.root, s.hold = name, cli, work / name / 'repo', work / name / 'hold'
        s.home = work / name / 'home'; s.home.mkdir(parents=True); s.hold.mkdir(); (s.hold / 'log').write_text('')
        s.env = dict(HOME=str(s.home), PATH=os.environ['PATH'], TMPDIR=str(work / name), LANG='C.UTF-8', GIT_NO_REPLACE_OBJECTS='1', PROBE_TREE=name)
        r = s.root; r.mkdir()
        plugin = (plugin or PLUGIN).replace('SLOW', str(slow)).replace('EACH', str(each)).replace('EXTRA', extra)
        t = {'.gitignore': 'node_modules/\ngenerated/\n', 'package.json': json.dumps(dict(name='fixture', private=True, type='module', devDependencies={'vitest': '5.0.3', 'vite': '8.4.0', 'oxlint': '1.90.0'})),
             'squeal.config.json': json.dumps({'lint': {'enabled': True, 'tools': ['oxlint'], 'include': ['src/**/*.js']}, 'complexity': {'enabled': False}, 'coverage': {'enabled': False}}),
             'test/a.test.js': "import { expect, test } from 'vitest'; test('a', () => expect(1).toBe(1));\n",
             '.oxlintrc.json': ROOTCFG(), 'base.json': BASECFG(), 'local.mjs': plugin, 'lib/static.mjs': "export const v = 's0';\n", 'lib/dyn.mjs': "export const v = 'd0';\n",
             'lib/req.cjs': "exports.v = 'r0';\n", 'lib/table.json': '{"v":"j0"}', 'packages/linked/package.json': '{"name":"linkedpkg","type":"module","exports":"./index.mjs"}', 'packages/linked/index.mjs': "export const v = 'l0';\n",
             'data/sync.txt': 'y0', 'data/late.txt': 'e0', 'data/prom.txt': 'p0', 'data/size.txt': 'aa', 'note.txt': '0', 'src/sub/x.js': src('x0'), 'src/sub/y5.js': src('y0'),
             **{f'src/f{i:02}.js': src(f'f{i}') for i in range(files)}, **more}
        for p, x in t.items(): (r / p).parent.mkdir(parents=True, exist_ok=True); (r / p).write_text(x)
        s.git('init', '-q', '-b', 'main'); s.git('config', 'user.name', 'probe'); s.git('config', 'user.email', 'probe@example.org')
        s.git('add', '.'); s.git('commit', '-qm', 'one')
        s.install(r); s.roots = [r]
        if second:
            w = work / name / 'second'; s.git('worktree', 'add', '-q', '-b', 'second', str(w)); s.install(w); s.roots.append(w)
        for r in s.roots:
            b = 'alt-' + r.name; s.git('checkout', '-q', '-b', b, root=r)
            for p, x in {'data/sync.txt': 'y-alt', 'src/f01.js': src('alt'), 'lib/dyn.mjs': "export const v = 'd-alt';\n", 'base.json': BASECFG(False)}.items(): (r / p).write_text(x)
            s.git('commit', '-qam', 'alt', root=r); s.git('checkout', '-q', '-', root=r)
    def install(s, r):
        shutil.copytree(work / 'deps/node_modules', r / 'node_modules', symlinks=True)
        (r / 'node_modules/linkedpkg').symlink_to('../packages/linked'); (r / 'node_modules/oxlint/bin/oxlint').write_text(BIN.replace('HOLD', json.dumps(str(s.hold))))
    def git(s, *a, root=None, ok=True): return run(root or s.root, s.env, 'git', *a, ok=ok)
    def start(s):
        for r in s.roots: run(r, s.env, *s.cli, 'start', ok=False)
    def stop(s):
        for r in s.roots:
            with contextlib.suppress(Exception): run(r, s.env, *s.cli, 'stop', ok=False)
    def kill(s):
        n = 0
        for p in Path('/proc').glob('[0-9]*'):
            with contextlib.suppress(OSError):
                if p.name != str(os.getpid()) and f'PROBE_TREE={s.name}\0'.encode() in (p / 'environ').read_bytes() and Path(os.readlink(p / 'exe')).name == 'squeal': os.kill(int(p.name), signal.SIGKILL); n += 1
        return n
    def query(s, sql, *a):
        db = s.root / '.git/squeal/lint.sqlite'
        if not db.exists(): return []
        for _ in range(20):
            try:
                with contextlib.closing(sqlite3.connect(db, timeout=10)) as con: return con.execute(sql, a).fetchall()
            except sqlite3.OperationalError: time.sleep(.1)
        return []
    def ids(s): return [w for w, in s.query('select distinct worktree_id from states')]
    def states(s):
        o = {}
        for w, p, *r in s.query('''select s.worktree_id, c.path, s.outcome, s.judged_blob, s.stale, s.reason, r.findings, s.judged_revision from states s join checks c on c.id=s.check_id left join results r on r.check_id=s.check_id and r.key=s.judged_key'''): o.setdefault(w, {})[p] = r
        return o
    def disk(s, r): return {str(p.relative_to(r)): blob(p) for p in r.glob('src/**/*.js') if not p.name.startswith('gen')}
    def match(s, r, st):
        # The states of this worktree: those whose blobs are its own.
        d = s.disk(r)
        for w, rows in st.items():
            rows = {p: v for p, v in rows.items() if not p.startswith('src/gen')}
            if (set(rows) <= set(d) if s.loose and rows else set(rows) == set(d)) and all(v[0] in ('pass', 'fail') and not v[2] and v[1] == d[p] for p, v in rows.items()): yield w, rows
    def busy(s):
        seen = {}
        for line in (s.hold / 'log').read_text().splitlines():
            v = json.loads(line); seen.setdefault(v['pid'], {}).update(v)
        return any('end' not in v and os.path.exists(f'/proc/{p}') for p, v in seen.items())
    def settle(s, limit=60, quiet=2.0):
        t, last, since = now(), None, now()
        while now() - t < limit:
            st = s.states()
            if st != last or s.busy(): last, since = st, now()
            if now() - since > quiet and all(any(True for _ in s.match(r, st)) for r in s.roots): return True
            time.sleep(.1)
        return False
    def fresh(s, r):
        files = sorted(s.disk(r)); a = ['node', 'node_modules/oxlint/bin/oxlint', '--format', 'json', '--threads', '1', '--', *files]
        p = sp.run(a, cwd=r, env={**s.env, 'FRESH': '1'}, capture_output=True, text=True)
        try: ds = json.loads(p.stdout)['diagnostics']
        except Exception: return 'no report: ' + (p.stdout + p.stderr)[:300]
        o = {f: [] for f in files}
        for d in ds: o.setdefault(d.get('filename'), []).append(d['message'])
        return {f: sorted(m) for f, m in o.items()}
    def compare(s, r):
        """None when equal, else what differs."""
        f = s.fresh(r)
        if isinstance(f, str): return f
        best = None
        for w, rows in s.states().items():
            diff = {}
            for p, want in f.items():
                v = rows.get(p); got = sorted(x['message'] for x in json.loads(v[4])) if v and v[4] else None
                if v is None and s.loose and not want: continue
                if v is None or v[0] not in ('pass', 'fail') or got != want: diff[p] = dict(state=v and [v[0], v[2], v[3]], got=got, want=want)
            if not diff: return None
            if best is None or len(diff) < len(best): best = diff
        return best if best is not None else 'no states'
    def lints(s):
        o = [json.loads(x) for x in (s.hold / 'log').read_text().splitlines()]
        return [x['names'] for x in o if x.get('kind') == 'lint']
def brief(d):
    if not isinstance(d, dict): return d
    p = next(iter(d)); return f'{len(d)} files, {p}: {json.dumps(d[p])[:700]}'
def wait(path, limit=30):
    t = now()
    while not path.exists():
        if now() - t > limit: raise TimeoutError(str(path))
        time.sleep(.002)
def swap(p, x):
    q = p.with_name(p.name + '.tmp~'); q.write_bytes(x if isinstance(x, bytes) else x.encode()); q.replace(p)
NEWS = """export default { meta: { name: 'local' }, rules: { d: { create: (c) => ({ Program(node) { if (c.sourceCode.text.includes('BAD')) c.report({ node, message: 'the bad ' + c.sourceCode.text.split('\\n')[0] }); } }) } } };
"""
OTHERCFG = BASECFG(False)
def own_config(t):
    for r in t.roots:
        (r / 'generated').mkdir(exist_ok=True); (r / 'generated/base.json').write_text(BASECFG()); (r / '.oxlintrc.json').write_text(ROOTCFG().replace('./base.json', './generated/base.json')); t.git('add', '-A', root=r); t.git('commit', '-qm', 'own', root=r, ok=False)
FINE = {**{f'src/f{i:02}.js': f'export const a = {i};\n' for i in range(6)}, 'src/sub/x.js': 'export const x = 1;\n', 'src/sub/y5.js': 'export const y = 1;\n', 'src/f02.js': 'export const a = 1; if (a) {}\n'}
def tries(t): return [(json.loads(x)['at'] / 1000, json.loads(x)['kind']) for x in (t.hold / 'log').read_text().splitlines() if json.loads(x).get('kind') in ('config', 'debug', 'lint')]
class Agent:
    """One Claude Code session that calls a tool all the time and keeps all it was told about lint."""
    def __init__(s, t, cli, r, sid): s.t, s.cli, s.r, s.sid, s.told = t, cli, r, sid, []
    def hook(s, name, event, **extra):
        root = Path(s.cli[1]).parent.parent if s.cli[0] == 'sh' else None; cmd = ['node', str(root / f'dist/{name}.mjs')] if root else [*s.cli, 'hook', 'claude-code', name]
        q = sp.run(cmd, cwd=s.r, env={**s.t.env, **({'CLAUDE_PLUGIN_ROOT': str(root)} if root else {}), 'CLAUDE_CODE_SESSION_ATTENDED': '1', 'CLAUDE_PROJECT_DIR': str(s.r)}, input=json.dumps(dict(session_id=s.sid, transcript_path='/dev/null', cwd=str(s.r), permission_mode='default', hook_event_name=event, **extra)), capture_output=True, text=True, timeout=40)
        o = q.stdout.strip()
        for x in o.replace('\\n', '\n').split('\n'):
            if 'lint' in x.lower() and ('FAIL lint' in x or 'PASS lint' in x or 'findings' in x or 'finding' in x or 'unknown' in x): s.told.append((name, x.strip()[:260]))
        return o
    def open(s): s.hook('session-start', 'SessionStart', source='startup'); s.hook('user-prompt-submit', 'UserPromptSubmit', prompt='go')
    def poke(s): s.hook('post-tool-batch', 'PostToolBatch', tool_calls=[{'tool_name': 'Edit'}])
    def poke2(s): return s.hook('post-tool-batch', 'PostToolBatch', tool_calls=[{'tool_name': 'Edit'}])
    def stop(s): s.hook('stop', 'Stop', stop_hook_active=False)
    def named(s, f): return [(('FAIL' if 'FAIL lint' in x else 'PASS'), (re.findall(r'the bad [^)]*?(\w+\.\d+)', x) or [''])[0]) for _, x in s.told if f in x and ('FAIL lint' in x or 'PASS lint' in x)]
def killall(t):
    for q in Path('/proc').glob('[0-9]*'):
        with contextlib.suppress(OSError):
            if q.name != str(os.getpid()) and f'PROBE_TREE={t.name}\0'.encode() in (q / 'environ').read_bytes(): os.kill(int(q.name), signal.SIGKILL)
import concurrent.futures as cf
by = dict(variants)
deps=work/'deps'; deps.mkdir(parents=True)
(deps/'package.json').write_text(json.dumps(dict(name='fixture',private=True,devDependencies={'vitest':'5.0.3','vite':'8.4.0','oxlint':'1.90.0'})))
run(deps,dict(os.environ),'pnpm','install','--node-linker=hoisted','--config.minimum-release-age=0')
def begin(name,cli,group=None):
    more={**FINE,**{f'src/f0{i}.js':f'export const a = {i}; // BAD f0{i}.0\n' for i in [1,2,4]}}
    if group: more['squeal.config.json']=json.dumps({'lint':{'enabled':True,'tools':['oxlint'],'include':['src/**/*.js']},'checks':[{'name':'style','lint':True,'at':group}],'complexity':{'enabled':False},'coverage':{'enabled':False}})
    t=Tree(name,cli,plugin=NEWS,more=more); own_config(t)
    if name=="checkout":
        t.git("checkout","-qb","review");swap(t.root/"src/f05.js","export const a = 5; // BAD f05.2\n");t.git("commit","-qam","branch");t.git("checkout","-q","main")
    t.start();return t
def rows(t):return {p[4:-3]:v[0] for x in t.states().values() for p,v in sorted(x.items())}
def meta(t):
    return {k.split(':')[0][5:]:json.loads(v) if v.startswith(('[','{')) else v for k,v in t.query("select key,value from meta where key like 'lint-cursor:%' or key like 'lint-quiet:%' or key like 'lint-held:%' or key like 'lint-failed:%'")}
def stamp(t):
    m=meta(t);cur=m.get('cursor',{});return (cur.get('revision'),cur.get('environment','?')[:6],len(m.get('quiet',[])),cur.get('refused',{}).get('quiet'),m.get('held'),str(m.get('failed',''))[:60])
def truth(t):return sorted(k[4:-3] for k,m in t.fresh(t.root).items() if m)
def words(o):return [x.strip().split('; ')[0][:180] for x in o.replace('\\n','\n').split('\n') if re.search('Lint:|Lint config|lint unknown|FAIL lint|PASS lint',x,re.I)]
def agent(t,i):return Agent(t,t.cli,t.root,f'44444444-2222-4333-8444-{i:012}')
def arm(t):
    for x in ('startedc','goc'): (t.hold/x).unlink(missing_ok=True)
    (t.hold/'armc').touch()
def config(t):return t.root/'generated/base.json'
def trip(t):
    wait(t.hold/'startedc',4); time.sleep(.04); swap(config(t),config(t).read_bytes()); (t.hold/'goc').touch(); b=now()
    while now()-b<.45:
        if 'refused' in meta(t).get('cursor',{}) or 'unknown' in rows(t).values():break
        time.sleep(.012)
    return rows(t),stamp(t)
def cut(t,i,bad=False):
    base=config(t).read_bytes(); arm(t); swap(config(t),BASECFG() if json.loads(base)==json.loads(OTHERCFG) else OTHERCFG)
    swap(t.root/'src/f03.js',f'export const a = {i}; // {"BAD" if bad else "ok"} f03.{i}\n'); return base,trip(t)
def finish(t):
    for x in ('goc','go','end'):(t.hold/x).touch()
    t.stop();killall(t)
def parallel(fn,items,n=2):
    with cf.ThreadPoolExecutor(n) as pool:list(pool.map(fn,items))
def watch(t,agent,secs,until=None):
    begin=now();last=None
    while now()-begin<secs:
        if agent:agent.poke()
        r=rows(t); m=meta(t); snap=(r,m.get('quiet',[]),m.get('held'))
        if snap!=last:say('WATCH',t.name,round(now()-begin,2),snap);last=snap
        if until and until(r,m): return True
        time.sleep(.18)
    return False
def commit(t,msg,paths=None):
    t.git('add',*(paths or ['src']));t.git('commit','-qm',msg)
def transitions(t):return t.query('select c.path,t.kind,t.revision from transitions t join checks c on c.id=t.check_id order by t.id')
def run2(kind):
    group='pause' if 'pause' in kind else 'commit' if 'hold' in kind else None
    t=begin(kind,by[mode],group);r=t.root;partial='partial' in kind
    try:
        if group=='commit':
            time.sleep(2.5)
            paths=['src/f03.js','src/f05.js'] if partial else sorted(t.disk(r))
            for path in paths:(r/path).write_text((r/path).read_text()+'// new\n')
            commit(t,'baseline');watch(t,None,34,lambda rr,m:rr.get('f03')=='pass' and rr.get('f05')=='pass')
        if not partial:assert t.settle(20,.5),rows(t)
        a=agent(t,11);a.open();a.poke();time.sleep(.4);a.told.clear();before=meta(t); first=len(t.lints());say('BEFORE',kind,before,rows(t))
        base,mark=cut(t,1,True);say('CUT',kind,mark,meta(t))
        if 'twice' in kind:
            arm(t);second=trip(t);time.sleep(.45);say('SECOND',kind,rows(t),meta(t),'busy',t.busy(),tries(t))
        swap(config(t),base)
        if 'kill' in kind:killall(t)
        if 'edit' in kind or partial:swap(r/'src/f05.js','export const a = 5; // BAD f05.2\n')
        if 'commit' in kind:commit(t,'during')
        if 'checkout' in kind:t.git('checkout','-q','review')
        if 'kill' in kind:t.start()
        watch(t,a,5,lambda rr,m:'refused' not in m.get('cursor',{}) and rr.get('f03')=='fail' and not partial)
        say('AFTER',kind,meta(t),rows(t),'told',a.told,'transitions',transitions(t))
        if group=='pause':a.stop()
        if group=='commit' and 'commit' not in kind:commit(t,'release')
        if partial:
            watch(t,a,34,lambda rr,m:rr.get('f03')=='fail' and rr.get('f05')=='fail');say('PARTIAL',kind,meta(t),rows(t),a.told)
            for p in sorted(t.disk(r)):
                if 'f03' not in p and 'f05' not in p:(r/p).write_text((r/p).read_text()+'// last\n')
            commit(t,'all')
        settled=t.settle(38,.6);a.poke();a.stop();a.poke();say('END',mode,kind,settled,meta(t),rows(t),'told',a.told,'transitions',transitions(t),'calls',t.lints()[first:],'diff',t.compare(r));
        if 'twice' in kind:rest.append(t);return
    except Exception:say('ERR',kind,traceback.format_exc());
    finish(t)
rest=[]
parallel(run2,['twice-edit','twice-kill','hold-partial-twice','pause-twice-edit','kill'],2)
starts={t.name:(len(tries(t)),len(t.lints())) for t in rest};time.sleep(60)
for t in rest:
    say('REST',t.name,starts[t.name],len(tries(t)),len(t.lints()),tries(t)[starts[t.name][0]:],meta(t));finish(t)
