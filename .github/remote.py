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
def mark(s):
 with trace.open('a') as f:f.write(f'{int(time.time()*1000)} MARK {s}\n')
def gate(case,names,limit):
 mark('begin '+case);pos=trace.stat().st_size
 t=time.monotonic();p=sp.run([sq,'status','--json',*(['--wait',str(limit)] if limit else []),*names],env=env,cwd=root,capture_output=True,text=True,timeout=limit/1000+25);elapsed=round(time.monotonic()-t,3)
 mark('end '+case);events=trace.read_text()[pos:].splitlines()
 try:v=json.loads(p.stdout)
 except ValueError:print('invalid',p.stdout[:280],p.stderr[:500]);v={}
 s=v.get('selection',{});files=s.get('testFiles',[])
 print('ROW',case,elapsed,p.returncode,s.get('outcome'),s.get('reason'),s.get('complete'),len(files),collections.Counter(x['state'] for x in files),v.get('revision'),v.get('testFileCounts'),v.get('testFilesByPhase'),v.get('remoteState'),'arrivals',sum(' ARRIVE ' in x for x in events),'full',sum(' FULL ' in x for x in events),'rows',sum(int(x.split()[3]) for x in events if ' WRITE ' in x),'err',p.stderr[-300:]);print('notes',str(v.get('daemonNotes',[])[-2:])[:500]);print('trace',*[x for x in events if ' PASS ' in x or (' RPC ' in x and int(x.split()[4])>200)][:8]);(out/(case+'.json')).write_text(json.dumps(dict(sec=elapsed,code=p.returncode,selected=s,revision=v.get('revision'),phase=v.get('testFilesByPhase'),notes=v.get('daemonNotes'))));
 pend=sorted(x['path'] for x in files if x['state']=='pending');line=[l for l in p.stderr.splitlines() if 'verdict' in l or 'Named' in l][-1:]
 print('SUMMARY',json.dumps(dict(version=label,trial=os.environ['TRIAL'],case=case,sec=elapsed,code=p.returncode,outcome=s.get('outcome'),reason=s.get('reason'),complete=s.get('complete'),files=len(files),states=collections.Counter(x['state'] for x in files),pending=pend[:3],waited=s.get('waitedMs'),line=(line or [''])[0][:420])))
 if p.returncode==0 and names:assert case!='red' and not set(other).intersection(names) and s['complete'] and set(x['path'] for x in files)==set(names) and all(x['state']=='current' and x['verdict']=='pass' for x in files),'WRONG PASS'
 return v
try:
 print(run(root,sq,'start')[:200]);time.sleep(.6)
 gate('wake',[path(501)],60000);print('guest',len(list((home/'there').rglob('m1.js'))))
 for epoch,head in enumerate(heads,1):
  if epoch==1:print(run(root,sq,'stop','--until-start')[:200])
  mark('change '+str(epoch));git(root,'checkout','-q','--detach',head)
  if epoch==1:print(run(root,sq,'start')[:200]);time.sleep(.5)
  else:
   n=trace.read_text().count(' ARRIVE ');end=time.monotonic()+24
   while time.monotonic()<end and trace.read_text().count(' ARRIVE ')==n:time.sleep(.1)
  gate(f'mixed{epoch}',mixed,20000);gate(f'plain{epoch}',mixed,0);gate(f'named{epoch}',named,20000);gate(f'long{epoch}',mixed,60000)
 (root/named[-1]).write_text("import {it} from 'vitest';it('fail',()=>{throw Error('RED')});")
 gate('red',[named[-1]],20000)
finally:
 print(run(root,sq,'stop',ok=False)[:150]);print('guest',len(list((home/'there').rglob('m1.js'))));print('summary',collections.Counter(l.split()[1] for l in trace.read_text().splitlines()))
