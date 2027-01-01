#!/usr/bin/env python3
"""inv.py <version> <out folder> <source project> [steps]: one daemon, one loopback machine, edits; every frame to the
machine is logged with its time. CLI_<version> is the program."""
import os,sys,time,json,subprocess,shutil,glob,re
ver,D,SRC=sys.argv[1],os.path.abspath(sys.argv[2]),os.path.abspath(sys.argv[3]); steps=(sys.argv[4] if len(sys.argv)>4 else 'big again long longcfg lock').split()
H=os.path.dirname(os.path.abspath(__file__)); assert not os.path.exists(D); os.makedirs(D); R=f'{D}/repo'
for d in 'home cfg/squeal data cache state run tmp there/run bin'.split(): os.makedirs(f'{D}/{d}',mode=0o700)
bins=':'.join(dict.fromkeys(os.path.dirname(shutil.which(x)) for x in('node','npm','pnpm') if shutil.which(x)))
env=dict(HOME=f'{D}/home',XDG_CONFIG_HOME=f'{D}/cfg',XDG_DATA_HOME=f'{D}/data',XDG_CACHE_HOME=f'{D}/cache',XDG_STATE_HOME=f'{D}/state',XDG_RUNTIME_DIR=f'{D}/run',TMPDIR=f'{D}/tmp',
  PATH=f'{D}/bin:{bins}:/usr/bin:/bin',GIT_CONFIG_NOSYSTEM='1',LANG='C.UTF-8',CI='1',GIT_AUTHOR_NAME='t',GIT_AUTHOR_EMAIL='t@t',GIT_COMMITTER_NAME='t',GIT_COMMITTER_EMAIL='t@t')
cli=os.environ['CLI_'+ver].split()
def sq(*a,t=60):
    try: r=subprocess.run(cli+list(a),cwd=R,env=env,stdin=subprocess.DEVNULL,capture_output=True,text=True,timeout=t); return r.stdout+r.stderr
    except subprocess.TimeoutExpired: return '(no answer)'
open(f'{D}/bin/ssh','w').write(f'''#!/bin/sh
HOME={D}/there XDG_RUNTIME_DIR={D}/there/run; export HOME XDG_RUNTIME_DIR; cd "$HOME"
unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_CACHE_HOME XDG_STATE_HOME
for cmd; do :; done
case "$cmd" in *runner-host*) exec /usr/bin/python3 {H}/tee.py {D}/wire "$cmd";; esac
exec sh -c "$cmd"
'''); os.chmod(f'{D}/bin/ssh',0o755)
subprocess.run(['cp','-a',SRC,R],check=True)
def w(p,s): os.makedirs(os.path.dirname(f'{R}/{p}') or R,exist_ok=True); open(f'{R}/{p}','w').write(s)
EV=f'{D}/long'; open(EV,'w').close()
def longtest(ms,n): w('test/slowprobe.test.ts',f"import {{test}} from 'vitest'; import {{appendFileSync}} from 'node:fs';\ntest('long {n}',async()=>{{ appendFileSync('{EV}','{n} start '+Date.now()+'\\n'); await new Promise(r=>setTimeout(r,{ms})); appendFileSync('{EV}','{n} end '+Date.now()+'\\n'); }},300000);\n")
longtest(10,0)
c=json.load(open(f'{R}/squeal.config.json')); c['baseline']={'onStart':'lookup-only'}; c.pop('complexity',None); w('squeal.config.json',json.dumps(c))
json.dump({"repositories":{R:{"target":"fake","runners":"all","lanes":"all","start":"eager","planning":"remote","environmentMode":"remote-key","whenLost":"not-run","diskCheck":{"enabled":False}}}},open(f'{D}/cfg/squeal/pools.json','w'))
g=lambda *a: subprocess.run(['git',*a],cwd=R,env=env,check=True,capture_output=True)
if os.path.exists(f'{R}/.git'): shutil.rmtree(f'{R}/.git')
g('init','-q','-b','main'); g('add','-A'); g('commit','-qm','one')
E=open(f'{D}/events','w',buffering=1); T0=time.time()
def log(k,x): E.write(json.dumps(dict(at=time.time(),k=k,x=x))+'\n'); print(f'{time.time()-T0:7.1f} {k} {x}'[:400],flush=True)
seen=''
def look():
    global seen
    s=sq('status','--full'); k=' | '.join(l.strip()[:170] for l in s.splitlines() if re.search(r'unknown|not listed|never run|no list|Known|Affected|cannot|timed out|Running|Queued|did not answer|current',l))[:900]
    if k!=seen: seen=k; log('status',k)
    return s
def watch(sec,done=lambda s:False):
    end=time.time()+sec
    while time.time()<end:
        if done(look()): return True
        time.sleep(float(os.environ.get('LOOK','.7')))
    return False
def wire(): return [json.loads(l) for l in open(f'{D}/wire')] if os.path.exists(f'{D}/wire') else []
def idle(s=6):
    fr=wire(); return bool(fr) and time.time()-max(f.get('end',f['at']) for f in fr if 'alive' not in f['head'][:80])>s
def change(p): 
    if os.path.exists(f'{R}/{p}'): open(f'{R}/{p}','a').write(f'\n// probe {time.time()}\n')
BIG=[p[len(R)+1:] for p in glob.glob(f'{R}/plugins/*/dist/cli/squeal.mjs')]+['src/runners/vitest/adapter.ts','src/runners/vitest/sources.ts','src/runners/js-graph/graph.ts']
def started(n,t=90):
    longtest(int(os.environ.get('LONG','50000')),n); end=time.time()+t
    while time.time()<end:
        if f'{n} start' in open(EV).read(): return True
        time.sleep(.2)
    log('note','long test did not start')
try:
    log('version',sq('--version').strip()); log('start',sq('start').strip()[:200])
    log('listed',watch(240,lambda s: idle(8) and ('closure' in ''.join(f['head'][:200] for f in wire()))))
    for k,st in enumerate(steps):
        if st in('long','longcfg'): started(k+1); time.sleep(2)
        log('edit',st)
        if st in('big','again','long'): [change(p) for p in BIG]
        if st=='longcfg': change('test/fixed-version.ts')
        if st=='lock':
            for f in('pnpm-lock.yaml','package-lock.json'):
                if os.path.exists(f'{R}/{f}'): s=open(f'{R}/{f}').read(); w(f,s+('\n# probe\n' if f[0:4]=='pnpm' else '\n\n'))
        watch(int(os.environ.get('AFTER','25')) if st=='big' else int(os.environ.get('MOST','100')),lambda s:idle(6) and st!='big')
finally:
    log('stop',sq('stop').strip()[:100])
    for f in glob.glob(f'{R}/.git/squeal/logs/daemon*.log'):
        if '/there/' not in f: shutil.copy(f,f'{D}/daemon.log')
