"""PROBE BRANCH ONLY (032-1220): processor time of each engine thread while a backlog runs on "another machine".
run.py <label> <package> <seconds> <out folder>"""
import collections, contextlib, json, os, re, shutil, sqlite3, subprocess as sp, sys, time
from pathlib import Path
label, package, seconds, out = sys.argv[1], Path(sys.argv[2]).resolve(), int(sys.argv[3]), Path(sys.argv[4]).resolve()
SHA = '1c4034343015b754f5892789f8f02141aeeb48ca'
B = Path(os.environ['TMPDIR'])/label[0]; H = B / 'h'
out.mkdir(parents=True)
for d in (H / '.config/squeal', H / 'there', B / 'tmp', B / 'run'): d.mkdir(parents=True)
(B / 'run').chmod(0o700)
(H / 'ssh').write_text('#!/bin/sh\nset -eu\nHOME="${0%/*}/there"\nexport HOME\ncd "$HOME"\nfor cmd; do :; done\nexec sh -c "$cmd"\n')
(H / 'ssh').chmod(0o755)
node = os.path.dirname(shutil.which('node'))
env = dict(HOME=str(H), PATH=f'{H}:{node}:/usr/bin:/bin', TMPDIR=str(B / 'tmp'), XDG_RUNTIME_DIR=str(B / 'run'), LANG='C.UTF-8',
           GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1', **{f'GIT_{a}_{b}': 'x@example.org' for a in ('AUTHOR', 'COMMITTER') for b in ('NAME', 'EMAIL')})
began = time.monotonic()
def say(*a): print(f'[{time.monotonic() - began:6.1f}]', *a, flush=True)
def run(cwd, *a, ok=True, wait=400):
    p = sp.run([str(x) for x in a], cwd=cwd, env=env, capture_output=True, text=True, timeout=wait)
    if ok and p.returncode: raise RuntimeError(f'{a[:4]}: {p.returncode} {p.stdout[-800:]} {p.stderr[-1500:]}')
    return (p.stdout + p.stderr).strip()
sq = [package / 'bin/squeal']
trees = [B / f'w{i}' for i in range(1, 5)]
src = os.environ['GITHUB_WORKSPACE'] + '/project'
run(B, 'git', 'clone', '-q', src, trees[0])
run(trees[0], 'git', 'checkout', '-q', '-B', 'w1', SHA)
for t in trees[1:]: run(trees[0], 'git', 'worktree', 'add', '-q', '-b', t.name, t, SHA)
if os.environ.get('PACKAGES') == 'cp':
    for t in trees + [H / 'there']: run(B, 'cp', '-al', src + '/node_modules', t / 'node_modules')
else:                                           # as the other machine does it: from the lockfile
    env['PATH'] += ':' + os.path.dirname(shutil.which('pnpm'))
    for t in trees: run(t, 'pnpm', 'install', '--frozen-lockfile')
def why():
    for root in [trees[0]] + [p.parent for p in (H / 'there').rglob('squeal.config.json') if (p.parent / 'pnpm-lock.yaml').exists() and 'fixtures' not in str(p)][:2]:
        nm = root / 'node_modules'
        say('packages of', root, nm.exists() and sorted(x.name for x in nm.iterdir())[:70])
        for f in ('.modules.yaml', '.pnpm/lock.yaml', '.pnpm-workspace-state-v1.json'):
            with contextlib.suppress(OSError):
                text = (nm / f).read_text(); (out / f"{root.name}-{f.replace('/', '-')}").write_text(text); say(f, len(text), hash(text), text[:700] if 'modules' in f else '')
        with contextlib.suppress(OSError): (out / f'{root.name}-folders').write_text('\n'.join(sorted(x.name for x in (nm / '.pnpm').iterdir())))
    for l in sorted((state / 'logs').glob('*.log')): say(l.name, l.read_text()[-1500:])
(H / '.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(trees[0]): dict(target='fake', runners=['vitest'], lanes='all',
    start='eager', planning='remote', environmentMode='remote-key', whenLost='not-run', diskCheck=dict(enabled=False))})))
state = trees[0] / '.git/squeal'
def sql(q, *a):
    try:
        with contextlib.closing(sqlite3.connect(f'file:{state}/store.sqlite?mode=ro', uri=True, timeout=10)) as db: return db.execute(q, a).fetchall()
    except sqlite3.OperationalError as e: return [('error', str(e))]
def keys(): return sql('select w.root,count(*),count(k.key),sum(k.pending is not null) from test_file_keys k join worktrees w on w.id=k.worktree_id group by 1')
time.sleep(3)
(B/'gits').touch()
(B/'wrap.c').write_text(r'''#include <stdio.h>
#include <unistd.h>
#include <sys/resource.h>
#include <sys/wait.h>
int main(int argc,char **argv){
 int pid=getppid(),st;struct rusage r;
 pid_t c=fork();if(c<0)return 115;
 if(!c){execv("/usr/bin/git",argv);_exit(113);}
 if(wait4(c,&st,0,&r)<0)return 114;
 FILE *f=fopen("LOGPATH","a");if(f){fprintf(f,"%d %.6f\n",pid,r.ru_utime.tv_sec+r.ru_stime.tv_sec+1e-6*(r.ru_utime.tv_usec+r.ru_stime.tv_usec));fclose(f);}
 return WIFEXITED(st)?WEXITSTATUS(st):128+WTERMSIG(st);
}'''.replace('LOGPATH',str(B/'gits')))
sp.run(['cc','-O2',str(B/'wrap.c'),'-o',str(H/'git')],check=True)
say(run(trees[0], *sq, 'import' , os.environ['TMPDIR']+'/results.json.gz', ok=False)[-600:])
for t in trees: say(run(t, *sq, 'start', ok=False)[-200:])
HOOK = lambda t, ev, **d: sp.run([str(x) for x in ([package / 'bin/squeal', 'hook', 'claude-code', ev] if (package / 'bundle.json').exists() else ['node', package / f'dist/{ev}.mjs'])],
    cwd=t, input=json.dumps(dict(d, cwd=str(t), session_id='11111111-1111-4111-8111-11111111111' + t.name[1], hook_event_name={'session-start': 'SessionStart', 'post-tool-batch': 'PostToolBatch'}[ev])),
    env=dict(env, CLAUDE_PLUGIN_ROOT=str(package), CLAUDE_PROJECT_DIR=str(t)), capture_output=True, text=True, timeout=20)
for t in trees:
    with contextlib.suppress(sp.TimeoutExpired): HOOK(t, 'session-start', source='startup')
end = time.monotonic() + float(os.environ.get('WAIT', '420'))
while time.monotonic() < end:
    k = keys()
    if len(k) == 4 and all(r[1] > 2000 and r[2] > .98 * r[1] for r in k): break
    said = ''.join(l.read_text() for l in (state / 'logs').glob('*.log')) if (state / 'logs').exists() else ''
    if 'refused:' in said: why(); raise SystemExit('the other machine was refused')
    say(k); time.sleep(10)
else:
    why(); raise SystemExit('the tests were never listed')
say('listed', keys())
time.sleep(15)
say(run(trees[0], *sq, 'status', '--full', ok=False)[-1500:])
def daemon():
    best = []
    for d in Path('/proc').iterdir():
        with contextlib.suppress(OSError, ValueError):
            if d.name.isdigit():
                c = (d / 'cmdline').read_bytes().replace(b'\0', b' ').decode(errors='replace')
                if str(package) in c and '/there/' not in c and re.search(r' (?:daemon|store|--serve-live(?:-inherited)?)(?: |$)|/dist/[^ ]*daemon[^ ]*\.mjs', c): best.append(int(d.name))
    return best
def threads(pid):
    r = {}
    for t in Path(f'/proc/{pid}/task').iterdir():
        with contextlib.suppress(OSError):
            s = (t / 'stat').read_text(); f = s[s.rindex(')') + 2:].split()
            r[t.name] = ((t / 'comm').read_text().strip(), int(f[11]) / 100, int(f[12]) / 100)
    return r
def kids(pid):                                 # processor time of ended children, from the kernel
    with contextlib.suppress(OSError):
        s = Path(f'/proc/{pid}/stat').read_text(); f = s[s.rindex(')') + 2:].split(); return (int(f[13]) + int(f[14])) / 100
    return 0
pids = daemon(); say('daemon', pids)
if not pids: raise SystemExit('no daemon')
UUID = re.compile(r'[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}|\.tmp/')
def learned():
    got = collections.Counter(); every = 0
    for k, v in sql("select key,value from meta where key like 'observed.%'"):
        if k == 'error': return {}, 0
        with contextlib.suppress(ValueError, AttributeError):
            for f, ps in json.loads(v).items():
                every += len(ps); got[f] += sum(1 for x in ps if isinstance(x, str) and UUID.search(x))
    return got, every
def io(): return {p: {k: int(v) for k, v in (l.split(': ') for l in Path(f'/proc/{p}/io').read_text().splitlines())} for p in pids if Path(f'/proc/{p}').exists()}

stat = lambda: [int(x) for x in open('/proc/stat').readline().split()[1:9]]
probe = B/'probe.log';probe.touch()
def bare_keys(stop, got):                         # how long files stand without a key: [time, {worktree: files}]
    with contextlib.closing(sqlite3.connect(f'file:{state}/store.sqlite?mode=ro', uri=True, timeout=1)) as db:
        last = None
        while not stop.is_set():
            with contextlib.suppress(sqlite3.OperationalError):
                now = dict(db.execute('select w.root,count(*) from test_file_keys k join worktrees w on w.id=k.worktree_id where k.key is null group by 1').fetchall())
                if now != last: got.append((round(time.time(), 2), now)); last = now
            stop.wait(.25)
def measure(name, secs, perf=False):
    import threading
    stop, bare = threading.Event(), []; watch = threading.Thread(target=bare_keys, args=(stop, bare), daemon=True); watch.start()
    a = {p: threads(p) for p in pids if Path(f'/proc/{p}').exists()}; s0 = stat(); t0 = time.time(); ms = int(t0 * 1000)
    def used(p):
        x=Path(f'/proc/{p}/stat').read_text().rsplit(')',1)[1].split();return (int(x[11])+int(x[12]))/os.sysconf('SC_CLK_TCK')
    start_cpu={p:used(p) for p in pids};g0=(B/'gits').stat().st_size
    l0, e0 = learned(); i0 = io()
    mark = probe.stat().st_size if probe.exists() else 0
    late = 60 if name == 'loop' else 0
    series = []; last = a; ended = []; k0 = {p: kids(p) for p in a}
    while time.time() - t0 < secs:
        time.sleep(2)
        for p in a: k = max(kids(p), k0[p]); ended.append((time.time() - t0, k - k0[p])); k0[p] = k
        cur = {p: threads(p) for p in a if Path(f'/proc/{p}').exists()}
        c = collections.Counter()
        for p in cur:
            for t, (n, u, s) in cur[p].items():
                o = last.get(p, {}).get(t, (n, 0, 0)); c[n] += u + s - o[1] - o[2]
        series.append((round(time.time(), 1), {n: round(v, 2) for n, v in c.items() if v >= .05})); last = cur
        if len(series) % 5 == 0:
            for t in trees:
                with contextlib.suppress(sp.TimeoutExpired):
                    HOOK(t, 'post-tool-batch', tool_calls=[dict(tool_name='Read', tool_use_id='x%d' % len(series), tool_input=dict(file_path=str(t / 'package.json')))])

    stop.set(); watch.join(5)
    s1 = stat(); d = [y - x for x, y in zip(s0, s1)]; total = collections.Counter()
    for _, c in series: total.update(c)
    wall = time.time() - t0
    runs = sql("select w.root,json_array_length(r.test_files),r.started_at-?,r.ended_at-?,r.end_state from runs r join worktrees w on w.id=r.worktree_id where r.ended_at>? order by r.ended_at", ms, ms, ms)
    l1, e1 = learned(); i1 = io(); more = collections.Counter({f: n - l0.get(f, 0) for f, n in l1.items() if n > l0.get(f, 0)})
    all_runs = [(r[0], r[1] - ms, [f['path'] if isinstance(f, dict) else f for f in json.loads(r[2])]) for r in sql("select worktree_id,ended_at,test_files from runs where ended_at>? order by ended_at", ms) if r[0] != 'error']
    ran = collections.Counter((w, f) for w, _, fs in all_runs for f in fs)
    res = dict(label=label, names=e1, names_more=e1 - e0, made_up_more=sum(more.values()), made_up_top=more.most_common(12), file_runs=sum(ran.values()), distinct=len(ran), most_repeated=ran.most_common(5),
               read_mb=round(sum(i1[p]['rchar'] - i0[p]['rchar'] for p in i1 if p in i0) / 1e6), write_mb=round(sum(i1[p]['wchar'] - i0[p]['wchar'] for p in i1 if p in i0) / 1e6), name=name, seconds=round(wall), cpu={n: round(v, 1) for n, v in total.most_common(14)}, engines=round(sum(v for n, v in total.items() if n.startswith('engine-')), 1),
               daemon=round(sum(total.values()), 1), busy=round(100 - 100 * (d[3] + d[4]) / sum(d), 1), steal=round(100 * d[7] / sum(d), 1),
               all_runs=all_runs, per_minute=[[sum(len(fs) for _, at, fs in all_runs if at // 60000 == m), round(sum(v for at, c in series for n, v in c.items() if int((at - t0) // 60) == m), 1)] for m in range(int(secs // 60))], bare=bare, groups=len(runs), files=sum(r[1] for r in runs if isinstance(r[1], int)), keys=keys(), runs=runs, series=series)
    res['kids_per_minute'] = [round(sum(v for at, v in ended if int(at // 60) == m), 1) for m in range(int(secs // 60))]
    with open(probe) as f:f.seek(mark);text=f.read()
    with open(B/'gits') as f:f.seek(g0);git=[float(u) for p,u in (l.split() for l in f) if int(p) in pids]
    say('METRIC',label,name,'wall',round(wall,2),'cpu',round(sum(used(p)-start_cpu[p] for p in pids),2),'children',round(sum(y for _,y in ended),2),'git',round(sum(git),3),'calls',len(git),'inventories',text.count('I'),'kept',text.count('K'),'files',len(ran),'file_runs',sum(ran.values()),'names_delta',e1-e0,'steal',round(100*d[7]/sum(d),3))
    say(json.dumps({k: v for k, v in res.items() if k not in ('series', 'all_runs', 'bare', 'runs')}))
    (out / f'{name}.json').write_text(json.dumps(res))
    if probe.exists():
        with open(probe) as f: f.seek(mark); (out / f'{name}.probe').write_text(f.read())
measure('rest', 40)
if os.environ.get('LOOP'):                      # test files that keep their scratch under random names in the project
    names = [f'test/scheduler/{x}.test.ts' for x in 'scratch-inputs slow-tier slow-activity checkpoints held-heal observed-inputs backlog-tiers timed-out-tier'.split()]
    names += [f'test/runners/vitest/{x}.test.ts' for x in 'reresolution affected observe sources run'.split()] + [f'test/daemon/{x}.test.ts' for x in 'handover died open'.split()] + ['test/integration/optimizer-off.test.ts']
    for t in trees:
        for f in names: (t / f).write_text((t / f).read_text() + f'// {t.name}\n')
    measure('loop', seconds, perf=bool(os.environ.get('PERF')))
    for l in sorted((state / 'logs').glob('*.log')): say(l.name, l.read_text()[-2500:])
    say(run(trees[0], *sq, 'status', '--full', ok=False)[-1500:])
    for t in trees: run(t, *sq, 'stop', ok=False)
    if (state / 'logs').exists(): shutil.copytree(state / 'logs', out / 'logs', dirs_exist_ok=True)
