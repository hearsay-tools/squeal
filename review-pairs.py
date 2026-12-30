import sys,os,time,pathlib,subprocess as sp,sqlite3,json,tempfile,shutil,re,collections
P=pathlib.Path
top=P(os.environ['TMPDIR']); label=os.environ['CASE'];out=P(os.environ['RUNNER_TEMP'])/'out';trace=out/'rpc.log';trace.write_text('')
base=P(tempfile.mkdtemp(prefix=label+'-',dir=top));root=base/'producer';root.mkdir();home=base/'home';home.mkdir();tmp=base/'tmp';tmp.mkdir();sq=P(os.environ['SQ'])
env=dict(HOME=str(home),PATH=os.environ['PATH'],TMPDIR=str(tmp),GIT_NO_REPLACE_OBJECTS='1',PROBE=str(trace),SQUEAL_RUNNER_HOST=str(P.cwd()/'plugins/claude-code/dist/cli/squeal.mjs'),RAYON_NUM_THREADS='2',TOKIO_WORKER_THREADS='2')
def run(r,*args,ok=True,input=None):
    c=sp.run(args,cwd=r,env=env,input=input,capture_output=True,text=True,timeout=100)
    if c.returncode and ok: raise Exception((args[1],c.returncode,c.stderr[:280]))
    return (c.stdout+c.stderr).strip()
def git(r,*args):return run(r,'git','-c','user.name=probe','-c','user.email=test@example.com',*args)

(home/'.config/squeal').mkdir(parents=True)
(home/'.config/squeal/pools.json').write_text(json.dumps({'repositories':{str(root):dict(target='fake',runners=['vitest'],lanes='all',start='on-demand',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))}}))
(home/'ssh').write_text('''#!/bin/sh
set -eu
HOME="${0%/*}/there"
export HOME
cd "$HOME"
for cmd; do :; done
exec sh -c "$cmd"
''');(home/'ssh').chmod(0o755)
env['PATH']=str(home)+':'+env['PATH']
for r in (root,home/'there'):
    (r/'node_modules').mkdir(parents=True);(r/'node_modules/vitest').symlink_to((P.cwd()/'node_modules/vitest').resolve())
(root/'.gitignore').write_text('node_modules/\n.build/\n')
git(root,'init','-qb','main')
(root/'package.json').write_text('{"type":"module"}')
(root/'vitest.config.mjs').write_text('''import fs from 'node:fs';
fs.mkdirSync('.build/dist',{recursive:true});
for(let i=0;i<500;i++){let p=`.build/dist/m${i}.js`; if(!fs.existsSync(p))fs.writeFileSync(p,'export default 42');}
export default {test:{include:["*.test.mjs"],maxWorkers:8}};
''')
(root/'squeal.config.json').write_text(json.dumps({'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'runner':{'tierSize':8,'backlogTierSize':8},'inputs':{'z*.test.mjs':['rules.txt']}}))
(root/'.build/dist').mkdir(parents=True)
for i in range(500):(root/f'.build/dist/m{i}.js').write_text('export default 42')
def path(i):return ('z' if i<128 else 'a')+f'{i:04}.test.mjs'
readers=[path(i) for i in range(128)];named=readers[-17:];sources=[f'lib{i}.mjs' for i in range(3)];other=['.github/workflows/check.yml','README.md','unused.txt'];mixed=named+sources+['rules.txt']+other
(root/'.github/workflows').mkdir(parents=True)
def write(i,epoch):
 imp=f"import {{x}} from './lib{i%3}.mjs';" if i<128 else 'const x=1;'
 (root/path(i)).write_text(f'''import fs from 'node:fs';import {{it,expect}} from 'vitest';{imp}
it('read {epoch}',async()=>{{await new Promise(r=>setTimeout(r,150)); expect(x).toBe(1);expect(fs.readFileSync('.build/dist/m{i%500}.js','utf8')).toBe('export default 42');}});
''')
def change(epoch):
 for i in range(111,128):write(i,epoch)
 for s in sources:(root/s).write_text(f'export const x=1;//{epoch}\n')
 for s in other+['rules.txt']:(root/s).write_text(f'# {epoch}\n')
def commit(name):git(root,'add','.');git(root,'commit','-qm',name);return git(root,'rev-parse','HEAD')
for i in range(3000):write(i,0)
change(0);first=commit('seed');heads=[]
for epoch in [1,2]:
 git(root,'checkout','-q','--detach',first)
 for i in range(500):write(i,epoch+5)
 before=commit('base');change(epoch);head=commit('head');heads.append(head);assert sorted(git(root,'diff','--name-only',before,head).splitlines())==sorted(mixed)
git(root,'checkout','-q','--detach',first)
import statistics as stats
bins={'head':sq,'base':P(os.environ['OLD'])}
records=[]
def measure(label,case,ix,paths,limit=0):
    t=time.perf_counter();p=sp.run([bins[label],'status','--json',*(['--wait',str(limit)] if limit else []),*paths],env=env,cwd=root,capture_output=True,text=True,timeout=limit/1000+25);elapsed=round(1000*(time.perf_counter()-t),2)
    v=json.loads(p.stdout);sel=v['selection'];counts=v['testFileCounts'];
    print('MEASURE',case,ix,label,elapsed,p.returncode,sel.get('reason'),len(sel['testFiles']),counts['current'],counts['pending'],v.get('revision'))
    if p.returncode==0:assert case!='snapshot' and sel['complete'] and all(x['state']=='current' and x['verdict']=='pass' for x in sel['testFiles'])
    records.append((case,ix,label,elapsed,p.returncode,sel.get('reason'),counts['pending']))
def pair(case,ix,paths,limit=0):
    for label in (['head','base'] if ix%2==0 else ['base','head']):measure(label,case,ix,paths,limit)
def summarize():
    for case in sorted(set(x[0] for x in records)):
        samples={}
        for lab in ['base','head']:
            rows=[r for r in records if r[0]==case and r[2]==lab];a=[r[3] for r in rows];samples[lab]=a
            if len(a)>1: print('SUMMARY',case,lab,len(rows),'ms: med/mean/p95/max',stats.median(a),round(stats.mean(a),2),sorted(a)[int(.95*(len(a)-1))],max(a),'codes/reasons',collections.Counter((r[4],r[5]) for r in rows),'queue active',sum(r[6]>0 for r in rows))
        d=[h-b for h,b in zip(samples['head'],samples['base'])]
        if d:print('DELTA',case,'median/mean/wins',stats.median(d),round(stats.mean(d),2),sum(x<0 for x in d))
try:
    print(run(root,sq,'start')[:200]);time.sleep(.6)
    measure('head','wake',0,[path(501)],60000)
    for i in range(20):pair('warm',i,[path(501)],20000)
    for epoch,head in enumerate(heads,1):
        if epoch==1:print(run(root,sq,'stop','--until-start')[:200])
        git(root,'checkout','-q','--detach',head)
        if epoch==1:print(run(root,sq,'start')[:200]);time.sleep(.5)
        # Same mixed paths and moving queue as the gate. First request promotes the readers.
        measure('head','prime',epoch,mixed,20000)
        for k in range(50):
            i=(epoch-1)*50+k;pair('snapshot',i,mixed)
            if k%5==0:pair('named',i//5,named,20000)
finally:
    summarize();print(run(root,sq,'stop',ok=False)[:150]);print('guest',len(list((home/'there').rglob('m1.js'))))
