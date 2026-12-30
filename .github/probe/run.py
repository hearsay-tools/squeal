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
    c=sp.run(args,cwd=r,env=env,input=input,capture_output=True,text=True,timeout=190)
    if c.returncode and ok: raise Exception((args[1],c.returncode,c.stderr[:280]))
    return (c.stdout+c.stderr).strip()
def git(r,*args):return run(r,'git','-c','user.name=probe','-c','user.email=test@example.com',*args)

root.mkdir(); git(root,'init','-q')
size=int(mode); burst=min(48,size//3)
(home/'.config/squeal').mkdir(parents=True)
(home/'ssh').write_text('''#!/bin/sh
set -eu
HOME="${0%/*}/there"
export HOME
cd "$HOME"
for cmd; do :; done
exec sh -c "$cmd"
''');(home/'ssh').chmod(0o755)
(home/'git').write_text('''#!/bin/sh
case "$1" in check-ignore|status|ls-files|cat-file|rev-parse|rev-list|diff|ls-remote|show|fetch) echo "child $1" >> "$PROBE";; esac
exec /usr/bin/git "$@"
''');(home/'git').chmod(0o755)
env['PATH']=str(home)+':'+env['PATH']
for r in (root,home/'there'):
    (r/'node_modules').mkdir(parents=True);(r/'node_modules/vitest').symlink_to((P.cwd()/'node_modules/vitest').resolve())
(root/'.gitignore').write_text('node_modules/\n.build/\n')
(root/'package.json').write_text('{"type":"module"}')
(root/'vitest.config.mjs').write_text('export default {test:{include:["*.test.mjs"],maxWorkers:4,isolate:false}};\n')
(root/'squeal.config.json').write_text('{"shared":{"ref":"refs/squeal","lookAgain":{"everySeconds":2,"forSeconds":180}},"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false},"runner":{"tierSize":96,"backlogTierSize":96}}')
for i in range(size):
    (root/f'f{i}.test.mjs').write_text('import {it} from "vitest";for(let i=0;i<44;i++)it(`read ${i}`,()=>{});\n')
git(root,'add','.');git(root,'commit','-qm','first')
remote=base/'remote.git'; out=base/'x.json.gz'; donor=root
git(root,'clone','-q','--bare',str(root),str(remote)); git(root,'remote','add','origin',str(remote));git(root,'fetch','-q','origin');git(root,'remote','set-head','origin','--auto')
env.update(GIT_AUTHOR_NAME='test',GIT_AUTHOR_EMAIL='test@example.com',GIT_COMMITTER_NAME='test',GIT_COMMITTER_EMAIL='test@example.com')
try:
    run(root,sq,'start');print('donated',run(root,sq,'run','--all','--wait','160000')[:158])
finally:run(root,sq,'stop',ok=False)
print('export',run(root,sq,'export','--out',out)[:130]);roots=[base/x for x in ('matches','peer1','peer2')];root=roots[0]
git(base,'clone','-q',str(remote),str(root))
for r in roots:
    if r!=root:
        git(root,'worktree','add','-qb',r.name,str(r));
        for f in r.glob('*.test.mjs'):f.write_text(f.read_text()+'// divergent\n')
        git(r,'commit','-qam','diverge')
    (r/'node_modules').mkdir();(r/'node_modules/vitest').symlink_to((P.cwd()/'node_modules/vitest').resolve())
(home/'.config/squeal/pools.json').write_text(json.dumps({'repositories':{str(root):dict(target='fake',runners=['vitest'],lanes='all',start='eager',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))}}))
store=root/'.git/squeal/store.sqlite'
trace.write_text('');t=time.monotonic()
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
            if ' '+k+' ' in cmd or k=='--serve-live' and '--serve-live-inherited' in cmd: pids[k+pid]=P('/proc')/pid
    print('pids',pids);return pids

def cpu():
    ticks=collections.Counter()
    for k,p in pids.items():
        if not p.exists():continue
        ticks[re.sub('[0-9]+','',k)]+=stat(p)[0]
        if label!='stable':
            for d in (p/'task').iterdir():
                try:
                    name=(d/'comm').read_text().strip()
                    if name.startswith(('engine-','writer-store','shared-results')):ticks[name[:13]+'_us']+=int((d/'schedstat').read_text().split()[0])//1000
                except (FileNotFoundError,ProcessLookupError):pass
    return ticks

def event(name):
    print(name,round(time.monotonic()-t,1),cpu(),q('select substr(worktree_id,1,6),count(*),sum(key is null) from test_file_keys group by 1'),q("select substr(worktree_id,1,6),count(*) from known_states where validity='current' group by 1"))
    with trace.open('a') as f:f.write('mark '+name+'\n')
try:
    for i,r in enumerate(roots):
        print(run(r,sq,'start')[:100]);
        if i==0:
            c=sqlite3.connect('file:'+str(store)+'?mode=ro',uri=True);q=lambda sql:c.execute(sql).fetchall()
        end=time.monotonic()+max(8,seconds)
        while time.monotonic()<end and q('select count(*) from test_file_keys where key is not null')[0][0]<(i+1)*size:time.sleep(.1)
        print([l[:160] for l in run(r,sq,'status','--full',ok=False).splitlines() if 'Remote:' in l or 'not listed' in l or 'shared' in l][:4])
    print(q('select substr(id,1,6),root from worktrees'));pids=find();event('registered')
    print('publish',run(donor,sq,'ci','publish',out)[:160]);event('published')
    time.sleep(2*seconds);event('quiet')
    print('import',q('select id,imported_at from imports'),q('select substr(worktree_id,1,6),refused,count(*) from import_rekeys group by 1,2'))
    with (root/'f1.test.mjs').open('a') as f:f.write('\n//changed\n')
    time.sleep(seconds);event('edit');git(root,'commit','-qam','changed');time.sleep(seconds);event('commit')
    with (root/'f1.test.mjs').open('a') as f:f.write("import fs from 'node:fs';it('read ignored',()=>{ for(let i=0;i<1200;i++){ try{ fs.readFileSync(`.build/dist/m${i}.js`); }catch{} }});\n")
    time.sleep(seconds);event('learn');print('exact',q("select substr(key,1,25),length(value) from meta where value like '%.build/dist/m%.js%' limit 10"))
    git(root,'commit','-qam','reads');time.sleep(seconds);event('head')
finally:
    phase='start';stats=collections.Counter();proof={};rows=collections.Counter();tabs=collections.Counter();who='';large=False
    for line in trace.read_text().splitlines()+['mark end']:
        l=line.split()
        if not l:continue
        if l[0]=='mark':
            print('window',phase,'calls',dict(stats),'rows',dict(rows),'tables',dict(tabs));phase=l[1];stats.clear();rows.clear();tabs.clear()
        if l[0]=='child':stats['child.'+l[1]]+=1
        if l[0]=='ignore' and int(l[2]):
            stats[l[1]]+=1;stats[l[1]+'.bytes']+=int(l[2]);
            if int(l[2])>2000:print('check-ignore',phase,line)
        if l[0]=='before':
            who=l[1][:6]
            if who=='shared':stats['shared.'+l[-1]]+=1
            context=line
        if l[0]=='sql' and int(l[-1])>=size: print('big',phase,context,line);large=True
        if l[0]=='tables' and label=='stable' and sum(json.loads(line[7:]).values())>=size: print('stable big',phase,line)
        if l[0]=='tables' and large:print(line);large=False
        if l[0]=='why' and phase!='start':print('pass',phase,line)
        if l[0]=='rows':rows[who]+=int(l[1]);
        if l[0]=='tables':tabs.update(json.loads(line[7:]))
        if l[0]=='lookup' or (l[0]=='sync' and l[2]=='imported=true'):stats[l[0]+'.'+l[1][:6]]+=1
        if l[0] in ('take','FULL','nulled'):print(phase,line)
    shutil.copyfile(trace,top/(label+'.shared.log'))
    for r in roots:print(run(r,sq,'stop',ok=False)[:44])
