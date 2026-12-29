#!/usr/bin/env python3
"""Independent join probe. All projects and homes are synthetic, local to this job."""
import collections, hashlib, json, os, pathlib, random, sqlite3, subprocess, sys, time
ROOT=pathlib.Path.cwd(); OUT=ROOT/'review-rows'; OUT.mkdir(exist_ok=True)
MODE=sys.argv[1]; VERSION=sys.argv[2]; SHARD=int(sys.argv[3]); COUNT=int(sys.argv[4])
NODE=os.environ['REVIEW_NODE']; INSTALL=ROOT/'review-install'
CLI=[str(INSTALL/'candidate'/'bin'/'squeal')] if VERSION=='head' else [NODE,str(INSTALL/'stable'/'dist/cli/squeal.mjs')]
BASE=pathlib.Path(os.environ['TMPDIR'])/f'join-{MODE}-{VERSION}-{SHARD}'
BASE.mkdir(mode=0o700); HOME=BASE/'home'; HOME.mkdir(mode=0o700)
ENV={'PATH':os.environ['PATH'],'HOME':str(HOME),'TMPDIR':str(BASE),'XDG_RUNTIME_DIR':str(HOME),'GIT_NO_REPLACE_OBJECTS':'1','CLAUDE_CODE_SESSION_ID':'review'}
ROWS=(OUT/f'{MODE}-{VERSION}-{SHARD}.jsonl').open('w',buffering=1)
def row(kind,**x):
    v=dict(kind=kind,version=VERSION,shard=SHARD,**x); ROWS.write(json.dumps(v,sort_keys=True)+'\n'); print('ROW',json.dumps(v,sort_keys=True),flush=True)
def call(args,cwd,stdin=None,env=None,timeout=25):
    p=subprocess.run(args,cwd=cwd,env=env or ENV,input=stdin,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout)
    return p

def cli(w,*args):
    began=time.monotonic()
    p=call(CLI+list(args),w,timeout=125 if args[0]=='stop' else 45)
    row('command',elapsedMs=round((time.monotonic()-began)*1000),worktree=w.name,args=list(args),code=p.returncode,stdout=p.stdout,stderr=p.stderr)
    return p

def status(w,*args):
    p=cli(w,'status','--json',*args)
    try: return json.loads(p.stdout)
    except ValueError: row('invalid-status',code=p.returncode,stdout=p.stdout,stderr=p.stderr); return {}

def git(w,*args,ok=(0,)):
    p=call(['git','-c','user.name=Review','-c','user.email=review@example.invalid','-c','core.hooksPath=/dev/null',*args],w)
    assert p.returncode in ok,(args,p.returncode,p.stdout,p.stderr)
    return p.stdout.strip()

def hook(w,name,event,paths=()):
    payload={'cwd':str(w),'session_id':'review-'+w.name,'hook_event_name':event,'source':'startup','prompt':'continue','tool_name':'Write','tool_input':{'file_path':str(w/paths[0]) if paths else str(w/'lib.mjs')},'tool_response':{'success':True}}
    cmd=CLI+['hook','claude-code',name] if VERSION=='head' else [NODE,str(INSTALL/'stable'/'dist'/f'{name}.mjs')]
    p=call(cmd,w,json.dumps(payload),env={**ENV,'CLAUDE_CODE_SESSION_ID':'review-'+w.name})
    assert p.returncode==0,(name,p.stderr)
    row('hook',worktree=w.name,name=name,payload=payload,code=p.returncode,stdout=p.stdout,stderr=p.stderr)

FILES=['fast','slow','manual','commit','stop']
def test_text(name,token,fail):
    return f'''import test from 'node:test';
import {{appendFileSync}} from 'node:fs';
import {{value}} from './lib.mjs';
if (!process.env.REVIEW_JUDGE) appendFileSync(process.env.HOME+'/test-starts.log',JSON.stringify({{file:{json.dumps(name)},pid:process.pid,cwd:process.cwd()}})+'\\n');
test({json.dumps(name+'-'+str(token))},()=>{{if ({str(fail).lower()} || value < 0) throw Error('oracle failure');}});
'''

def put(w,name,text):
    p=w/name; temp=w/'.review-write'; temp.write_text(text); temp.replace(p)

repo=BASE/'repo'; repo.mkdir(); git(repo,'init','-q','-b','main')
config={'nodeTest':[{'name':'app','include':['*.test.mjs']}], 'checks':[
 {'name':n,'runner':'nodeTest','tests':[n+'.test.mjs'],'at':n} for n in ['manual','commit','stop']],
 'slow':{'include':['slow.test.mjs']},'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},
 'complexity':{'enabled':False},'lint':{'enabled':True,'tools':['eslint'],'include':['lint.mjs']},
 'inputs':{'fast.test.mjs':['declared.txt']}}
(repo/'squeal.config.json').write_text(json.dumps(config))
(repo/'package.json').write_text('{"type":"module"}')
(repo/'.gitignore').write_text('node_modules/\n.review-write\n')
(repo/'eslint.config.mjs').write_text("export default [{rules:{'no-debugger':'error'}}];\n")
(repo/'lint.mjs').write_text('export const lint = 1;\n')
(repo/'declared.txt').write_text('seed\n'); (repo/'lib.mjs').write_text('export const value = 1;\n')
for n in FILES:(repo/(n+'.test.mjs')).write_text(test_text(n,0,False))
git(repo,'add','.'); git(repo,'commit','-qm','seed')
worktrees=[repo]
for i in [1,2]:
    w=BASE/f'wt{i}'; git(repo,'worktree','add','-qb',f'w{i}',str(w)); worktrees.append(w)
for w in worktrees:
    (w/'node_modules').mkdir(); (w/'node_modules'/'eslint').symlink_to(ROOT/'node_modules'/'eslint')
    started=cli(w,'start'); assert started.returncode==0,started.stderr
    hook(w,'session-start','SessionStart')
    cli(w,'run','--all','--wait','15000'); cli(w,'run','lint','--wait','15000')

counters=collections.Counter(); rng=random.Random(253000+SHARD)
def starts():
    p=HOME/'test-starts.log'
    return len(p.read_text().splitlines()) if p.exists() else 0

def judge(w,name):
    p=call([NODE,'--test',name+'.test.mjs'],w,env={**ENV,'REVIEW_JUDGE':'1'})
    assert p.returncode in (0,1),(p.stdout,p.stderr)
    return 'pass' if p.returncode==0 else 'fail'

def inspect(w,series,phase):
    v=status(w,'.'); selection=v.get('selection',v.get('named',{})); seen={f['path']:f for f in selection.get('testFiles',[])}
    for name in FILES:
        f=seen.get(name+'.test.mjs'); expected=judge(w,name); verdict=f.get('verdict') if f else None
        recorded=bool(f and f.get('state')=='current')
        current=recorded and selection.get('complete',False) and v.get('daemon',{}).get('state')=='alive'
        # A recorded snapshot while stopped is explicitly not a live verdict.
        missing=not current or verdict not in ('pass','fail')
        wrong=current and verdict=='pass' and expected=='fail'
        mismatch=current and verdict in ('pass','fail') and verdict!=expected
        counters['judged']+=1; counters['missing']+=missing; counters['wrongPasses']+=wrong; counters['mismatches']+=mismatch
        row('judged',series=series,phase=phase,worktree=w.name,file=name,oracle=expected,verdict=verdict,current=current,recordedCurrent=recorded,missing=missing,wrongPass=wrong,mismatch=mismatch,evidence=f)
    return v

def store_snapshot():
    p=repo/'.git/squeal/store.sqlite'
    db=sqlite3.connect(p); result={}
    result['integrity']=db.execute('pragma integrity_check').fetchall()
    result['foreign']=db.execute('pragma foreign_key_check').fetchall()
    result['orphans']=db.execute('select count(*) from known_states k left join checks c on c.id=k.check_id where c.id is null').fetchone()[0]
    result['resultOrphans']=db.execute('select count(*) from results r left join checks c on c.id=r.check_id where c.id is null').fetchone()[0]
    result['currentResults']=db.execute('select distinct r.check_id,r.key,r.outcome from results r join test_file_keys f on f.key=r.key order by 1,2,3').fetchall()
    result['known']=db.execute('select worktree_id,check_id,outcome,validity from known_states order by 1,2').fetchall()
    db.close(); return result

def close():
    for w in worktrees: cli(w,'stop','--until-start')

try:
    # One deterministic control series: real pass, edit to fail, edit to pass.
    for w in worktrees[:2]:
        for step,fail in enumerate([False,True,False]):
            put(w,'fast.test.mjs',test_text('fast',90000+step,fail))
            hook(w,'post-tool-batch','PostToolUse',['fast.test.mjs'])
            v=status(w,'--wait=15000','fast.test.mjs')
            expected='fail' if fail else 'pass'
            f=v.get('selection',{}).get('testFiles',[])
            row('control',worktree=w.name,step=step,expected=expected,status=v)
            assert v.get('testFilesListed') and v.get('selection',{}).get('result')==expected,(step,v)
            assert len(f)==1 and f[0]['state']=='current' and f[0]['verdict']==expected,(step,f)
            assert judge(w,'fast')==expected
    if MODE=='control':COUNT=0
    for series in range(COUNT):
        active=worktrees[:2+(series%2)]; before=starts(); actions=[]
        for w in active:
            hook(w,'user-prompt-submit','UserPromptSubmit')
            chosen=rng.sample(FILES,rng.randint(1,3))
            for name in chosen:
                put(w,name+'.test.mjs',test_text(name,series+1,rng.choice([False,False,True])))
            if rng.randrange(3)==0: put(w,'lib.mjs',f'export const value = {rng.choice([1,-1])}; // {series}\n'); actions.append('dependency')
            if rng.randrange(4)==0: put(w,'declared.txt',str(series)+'\n'); actions.append('input')
            put(w,'lint.mjs','debugger;\n' if series%2 else 'export const lint = 1;\n')
            hook(w,'post-tool-batch','PostToolUse')
            if rng.randrange(3)==0:
                git(w,'add','.'); git(w,'commit','-qm',f'edit {series}'); actions.append('commit')
            if rng.randrange(4)==0:
                git(w,'add','.'); git(w,'commit','-qm',f'branch base {series}',ok=(0,1))
                original=git(w,'branch','--show-current'); branch=f'side-{series}-{w.name}'
                git(w,'checkout','-qb',branch); put(w,'fast.test.mjs',test_text('fast',10000+series,True))
                git(w,'add','fast.test.mjs');git(w,'commit','-qm','side')
                git(w,'checkout','-q',original); put(w,'fast.test.mjs',test_text('fast',20000+series,False))
                git(w,'add','fast.test.mjs');git(w,'commit','-qm','ours')
                git(w,'merge','--no-edit',branch,ok=(1,)); actions.append('merge-conflict')
                status(w,'--wait=50','fast.test.mjs'); status(w,'--wait=50')
                put(w,'fast.test.mjs',test_text('fast',30000+series,rng.choice([True,False])))
                git(w,'add','fast.test.mjs'); git(w,'commit','-qm','resolved')
                hook(w,'post-tool-batch','PostToolUse')
            if rng.randrange(6)==0:
                cli(w,'stop'); cli(w,'start'); hook(w,'session-start','SessionStart'); actions.append('restart')
            # End a real turn; cover stop-group scheduling before explicit demand.
            hook(w,'stop','Stop')
            cli(w,'run','--slow','--wait','5000')
            # Named demand covers edit and slow; explicit group requests cover held groups.
            status(w,'--wait=5000','fast.test.mjs','slow.test.mjs')
            for group in ['manual','commit','stop']: cli(w,'run',group,'--wait','5000')
            cli(w,'run','lint','--wait','5000')
            status(w,'--wait=100')
            inspect(w,series,'settled')
        counters['series']+=1; counters['starts']+=starts()-before
        row('series',series=series,actions=actions,worktrees=len(active),starts=starts()-before)
        if MODE=='B':
            close(); before_store=store_snapshot()
            for w in active: cli(w,'start')
            for w in active: inspect(w,series,'reopened')
            close(); after_store=store_snapshot()
            lost=sorted(set(map(tuple,before_store['currentResults']))-set(map(tuple,after_store['currentResults'])))
            for data in [before_store,after_store]:
                assert data['integrity']==[('ok',)] and not data['foreign'] and data['orphans']==0 and data['resultOrphans']==0,data
            assert not lost,lost
            # Open and answer with the TAG'S immutable bundle on this same closed store.
            stable=[NODE,str(INSTALL/'stable/dist/cli/squeal.mjs')]
            for w in active:
                p=call(stable+['status','--json','.'],w)
                parsed=json.loads(p.stdout)
                row('rollback',series=series,worktree=w.name,code=p.returncode,status=parsed)
                sf=parsed.get('selection',parsed.get('named',{})).get('testFiles',[])
                by={f['path']:f for f in sf}
                for name in FILES:
                    f=by.get(name+'.test.mjs'); expected=judge(w,name)
                    assert f is not None and f.get('verdict')==expected,('rollback',name,expected,f)
            row('store',series=series,before=before_store,after=after_store,lost=lost)
            counters['reopens']+=1
            for w in worktrees:cli(w,'start')
    row('summary',totalStarts=starts(),**counters)
    assert counters['wrongPasses']==0 and counters['mismatches']==0,dict(counters)
finally:
    # Synthetic diagnostics only, before final stop can replace an exit record.
    for f in BASE.rglob('*.log'):
        if f.is_file() and f.name!='test-starts.log':
            row('diagnostic',path=str(f.relative_to(BASE)),tail=f.read_text(errors='replace')[-10000:])
    close()
    ROWS.close()
