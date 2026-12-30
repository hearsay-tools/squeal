import sys,os,time,pathlib,subprocess as sp,sqlite3,json,tempfile,shutil,re,collections
P=pathlib.Path
top=P(os.environ['TMPDIR']); label,mode,seconds=sys.argv[1:]; seconds=int(seconds)
base=P(tempfile.mkdtemp(prefix=label+'-',dir=top))
root=base/'producer'
home=base/'home'; home.mkdir(); tmp=base/'tmp'; tmp.mkdir()
trace=top/'probe.log'; trace.write_text(''); bundle=P.cwd()/'plugins/claude-code/dist/cli/squeal.mjs'
sq=top/('stable/plugins/claude-code/bin/squeal' if label=='stable' else label)
env=dict(HOME=str(home),PATH=os.environ['PATH'],TMPDIR=str(tmp),GIT_NO_REPLACE_OBJECTS='1',PROBE=str(trace),SQUEAL_RUNNER_HOST=str(bundle),RAYON_NUM_THREADS='2',TOKIO_WORKER_THREADS='2')
if label=='stable':env.update(NODE_OPTIONS='--require='+str(top/'hook.cjs'))

def run(r,*args,ok=True,input=None):
    c=sp.run(args,cwd=r,env=env,input=input,capture_output=True,text=True,timeout=100)
    if c.returncode and ok: raise Exception((args[1],c.returncode,c.stderr[:280]))
    return (c.stdout+c.stderr).strip()
def git(r,*args):return run(r,'git','-c','user.name=probe','-c','user.email=test@example.com',*args)

root.mkdir(); git(root,'init','-q')
size=int(mode); burst=min(48,size//3)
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
(root/'package.json').write_text('{"type":"module"}')
(root/'vitest.config.mjs').write_text('''import fs from 'node:fs';
fs.mkdirSync('.build/dist',{recursive:true});
for(let i=0;i<48;i++){let p=`.build/dist/m${i}.js`; if(!fs.existsSync(p))fs.writeFileSync(p,'export default 42');}
export default {test:{include:["*.test.mjs"],maxWorkers:8}};
''')
(root/'squeal.config.json').write_text('{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false},"runner":{"tierSize":8,"backlogTierSize":8}}')
for i in range(size):
    (root/f'f{i}.test.mjs').write_text(f'''import fs from 'node:fs';import {{it,expect}} from 'vitest';
it('read',async()=>{{await new Promise(r=>setTimeout(r,150)); expect(fs.readFileSync('.build/dist/m{i}.js','utf8')).toBe('export default 42');}});
''')
git(root,'add','.');git(root,'commit','-qm','first')
(root/'.build/dist').mkdir(parents=True)
for i in range(48):(root/f'.build/dist/m{i}.js').write_text('export default 42')
store=root/'.git/squeal/store.sqlite'

def stat(p):
    st=(p/'stat').read_text().rsplit(') ',1)[1].split()
    io=dict(x.split(': ') for x in (p/'io').read_text().splitlines())
    return [int(st[11])+int(st[12]),int(st[13])+int(st[14]),int(io['rchar']),int(io['wchar'])]

def find():
    pids={}
    for line in sp.check_output(['ps','-eo','pid,args'],text=True).splitlines()[1:]:
        pid,cmd=line.split(None,1)
        if str(base) not in cmd:continue
        for k in ('daemon','store','--serve-live'):
            if ' '+k+' ' in cmd or k=='--serve-live' and '--serve-live-inherited' in cmd: pids[k]=P('/proc')/pid
    print('pids',pids);return pids

def cpu():
    ticks=collections.Counter()
    for k,p in pids.items():
        ticks[k]=stat(p)[0]
        if label!='stable':
            for d in (p/'task').iterdir():
                try:
                    name=(d/'comm').read_text().strip()
                    if name.startswith(('engine-','writer-store')):ticks[name.split('-')[0]+'_us']+=int((d/'schedstat').read_text().split()[0])//1000
                except (FileNotFoundError,ProcessLookupError):pass
    return ticks

def record(event):
    global old,last
    total=cpu();lines=trace.read_text().splitlines();tx=lines[last:];last=len(lines)
    tables=collections.Counter(); jobs=collections.Counter(); rows=0
    for l in tx:
        if l.startswith('tables '):tables.update(json.loads(l[7:]))
        if l.startswith('sql '):
            job,n=l[4:].rsplit(' ',1);jobs[job]+=int(n)
        if l.startswith('rows '):rows+=int(l[5:])
    print('event',event,round(time.monotonic()-start,2),'cost',dict(total-old),'rows',rows,'jobs',dict(jobs),'keys',tables['test_file_keys'],'nulls',sum(v for k,v in tables.items() if k.startswith('null:')),'now',q('select count(*),sum(key is null) from test_file_keys'))
    for l in tx:
        if l.startswith('tables '):
            txdict=json.loads(l[7:]);
            if 'test_file_keys' in txdict:print('key writes',txdict['test_file_keys'])
        if l.startswith('sql ') and int(l.split()[-1])>1:print(l)
        if l.startswith(('FULL','nulled','why','seed','report','narrow','revoke')):print(l)
    old=total
print(label,size,burst,'ticks/s',os.sysconf('SC_CLK_TCK'))
try:
    start=time.monotonic();print(run(root,sq,'start')[:200]);time.sleep(.4);pids=find()
    c=sqlite3.connect('file:'+str(store)+'?mode=ro',uri=True);q=lambda sql:c.execute(sql).fetchall()
    old=collections.Counter();last=0;record('init')
    for i in range(burst):
        with (root/f'f{i}.test.mjs').open('a') as f:f.write('\n// edit\n')
    end=time.monotonic()+seconds;done=0;running=0;quiet=0
    while time.monotonic()<end:
        time.sleep(.02)
        runs=q('select end_state,revision,json_array_length(test_files) from runs order by started_at')
        n=sum(y[0]!=None for y in runs)
        if label!='stable' and any(l.startswith('report ') for l in trace.read_text().splitlines()[last:]) and n==done:record('arrived '+str(n+1))
        if n>done:
            record('completed '+str(n));print('runs',runs[done:n]);done=n;quiet=time.monotonic()
        if not running and q('select count(*) from test_file_keys')[0][0]==size:running=1;record('run-start')
        if quiet and time.monotonic()-quiet>min(6,seconds/4) and done==len(runs):break
    record('end'); print('outcomes',q('select kind,outcome,count(distinct test_path) from results join checks on check_id=checks.id group by 1,2'))
    print('observed count',len({n for value, in q("select value from meta where key like 'observed.%'") for n in re.findall(r'\.build/dist/m\d+\.js',value)}));print('observed',q("select substr(key,1,25),length(value) from meta where value like '%.build/dist/m%.js%' limit 6"))
    print(run(root,sq,'status','--full',ok=False)[:1250]);print('guest',len(list((home/'there').rglob('m1.js'))))
finally:
    print(run(root,sq,'stop',ok=False)[:120])
