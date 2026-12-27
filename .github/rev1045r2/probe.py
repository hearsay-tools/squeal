"""Independent shipping-binary Stop probes. Verdicts come from SQLite and plain runs."""
import concurrent.futures as cf,collections,hashlib,json,os,pathlib as P,re,shutil,signal,sqlite3,subprocess as sp,sys,tempfile,threading,time,uuid
W=P.Path.cwd();OUT=W/'evidence'/os.environ.get('PROBE_ROUND','matrix');OUT.mkdir(parents=True,exist_ok=True)
def emit(**v):print(json.dumps(v),flush=True)
def run(args,cwd,env,stdin=None,timeout=40):
    began=time.time_ns()//1000;clock=time.monotonic()
    try:
        p=sp.run(list(map(str,args)),cwd=cwd,env=env,input=stdin,text=True,stdout=sp.PIPE,stderr=sp.PIPE,timeout=timeout)
        code,out,err=p.returncode,p.stdout,p.stderr
    except sp.TimeoutExpired as e:code,out,err=124,'','probe command deadline'
    return dict(args=list(map(str,args)),code=code,out=out,err=err,begin_us=began,end_us=time.time_ns()//1000,elapsed_s=time.monotonic()-clock)
def parsed(r):
    try:return json.loads(r['out'])
    except Exception:return {}
def context(r):
    p=parsed(r);return p.get('reason','') or p.get('hookSpecificOutput',{}).get('additionalContext','')
def failures(calls,s):return sum(len(re.findall(r'^FAIL\s+',context(c),re.M)) for c in calls if c.get('session')==s)
def recoveries(calls,s):
    total=0
    for c in calls:
        if c.get('session')!=s:continue
        text=context(c)
        total+=sum(map(int,re.findall(r'^PASS\s+(\d+) checks recovered',text,re.M)))
        text=re.sub(r'^PASS\s+\d+ checks recovered[^\n]*','',text,flags=re.M)
        total+=len(re.findall(r'^PASS\s+\S',text,re.M))
    return total
class Fixture:
    def __init__(self,tag,runner,groups,wait_ms=3000,label='churn'):
        self.tag,self.runner,self.groups,self.wait_ms=tag,runner,groups,wait_ms
        self.dir=P.Path(tempfile.mkdtemp(prefix='r1045-'));self.root=self.dir/'repo';self.root.mkdir();self.home=self.dir/'home';self.home.mkdir()
        self.label=f'{tag}-{runner}-{int(groups)}-{label}';self.out=OUT/self.label;self.out.mkdir()
        self.calls=[];self.sessions=[str(uuid.uuid4()),str(uuid.uuid4())];self.edited_at=0;self.runlog=self.dir/'executions.jsonl';self.gate=self.dir/'gate'
        self.env={**os.environ,'HOME':str(self.home),'XDG_CONFIG_HOME':str(self.home/'.config'),'XDG_STATE_HOME':str(self.home/'.state'),'XDG_CACHE_HOME':str(self.home/'.cache'),'XDG_DATA_HOME':str(self.home/'.data'),'TMPDIR':str(self.dir),'SQUEAL_RUNNER_HOST':str(W/'hosts'/tag/'cli/squeal.mjs'),'CI':'1','SQUEAL_HOOK_DEBUG':'1','PROBE_EXECUTIONS':str(self.runlog),'PROBE_GATE':str(self.gate),'GIT_AUTHOR_NAME':'Review','GIT_AUTHOR_EMAIL':'review@example.invalid','GIT_COMMITTER_NAME':'Review','GIT_COMMITTER_EMAIL':'review@example.invalid'}
        for n in ['package.json','package-lock.json']:shutil.copy2(W/'tools'/n,self.root/n)
        (self.root/'node_modules').symlink_to(W/'tools/node_modules',target_is_directory=True)
        self.put('.gitignore','node_modules\n');self.edit(True,'baseline')
        self.path='x.test.mjs'
        imports="import test from 'node:test';import assert from 'node:assert/strict';" if runner=='nodeTest' else "import{test,expect}from'vitest';"
        assertion="assert.equal(value,1);" if runner=='nodeTest' else "expect(value).toBe(1);"
        self.put(self.path,imports+"import fs from'node:fs';import{setTimeout as sleep}from'node:timers/promises';import{value,token}from'./source.mjs';test('owed',async()=>{if(!process.env.PROBE_PLAIN){fs.appendFileSync(process.env.PROBE_EXECUTIONS,JSON.stringify({token,value,pid:process.pid,at:Date.now()})+'\\n');while(fs.existsSync(process.env.PROBE_GATE))await sleep(20);} "+assertion+"});\n")
        self.put('vitest.config.mjs',"export default{test:{include:['x.test.mjs'],maxWorkers:1,fileParallelism:false,watch:false}};\n")
        config=dict(baseline={'onStart':'lookup-only'},coverage={'enabled':False},lint={'enabled':False},complexity={'enabled':False},interrupt={'onRegression':False},stop={'waitMs':1500,'slowWaitMs':wait_ms,'maxHolds':1},runner={'timeoutMs':30000,'hostIdleMinutes':0})
        if runner=='nodeTest':config['nodeTest']=[{'name':'app','include':['x.test.mjs']}];self.put('vitest.config.mjs',"export default{test:{include:['none/*.test.mjs']}};\n")
        if groups:config['checks']=[{'name':'suite','runner':runner,'at':'stop'}]
        self.put('squeal.config.json',json.dumps(config))
        for args in [['git','init','-qb','main'],['git','add','-A'],['git','commit','-qm','fixture']]:assert run(args,self.root,self.env)['code']==0
    def put(self,n,s):(self.root/n).write_text(s)
    def edit(self,good,token,nonce=0):
        tmp=self.dir/'source-next.mjs';tmp.write_text(f'export const value={int(good)};export const token={json.dumps(token)};//{nonce}\n');os.replace(tmp,self.root/'source.mjs');self.edited_at=time.time_ns()//1000
    def cli(self,*args,timeout=40):
        r=run([W/'bins'/self.tag,*args],self.root,self.env,timeout=timeout);self.calls.append(r);return r
    def hook(self,name,session):
        payload=dict(cwd=str(self.root),session_id=session,hook_event_name={'session-start':'SessionStart','user-prompt-submit':'UserPromptSubmit','post-tool-use':'PostToolUse','stop':'Stop','stop-slow':'Stop','session-end':'SessionEnd'}[name],tool_name='Edit',tool_input={'file_path':str(self.root/'source.mjs')},tool_response={'ok':True},prompt='continue review')
        r=run([W/'bins'/self.tag,'hook','codex',name],self.root,self.env,json.dumps(payload),timeout=15);r.update(hook=name,session=session);self.calls.append(r);return r
    def pair(self,sessions,duplicate=False):
        with cf.ThreadPoolExecutor(max_workers=8) as pool:
            jobs=[pool.submit(self.hook,n,s) for s in sessions for _ in range(2 if duplicate else 1) for n in ['stop','stop-slow']]
            return [j.result() for j in jobs]
    def snapshot(self):
        r=self.cli('status','.','--json');d=parsed(r);self.wid=d.get('worktreeId');return d
    def settle(self,wanted,seconds=15):
        end=time.monotonic()+seconds
        while time.monotonic()<end:
            d=self.snapshot();files=d.get('selection',{}).get('testFiles',[])
            if d.get('selection',{}).get('complete') and len(files)==1 and files[0]['state']=='current' and files[0]['verdict']==wanted:return d
            time.sleep(.1)
        raise RuntimeError(json.dumps(dict(error='did not settle',status=d))[:7000])
    def compare(self,phase,status):
        db=sqlite3.connect('file:'+str(self.root/'.git/squeal/store.sqlite')+'?mode=ro',uri=True);db.row_factory=sqlite3.Row
        sql="SELECT k.outcome,k.validity,t.key,t.revision,r.outcome result_outcome,r.run_id,r.recorded_at FROM checks c JOIN known_states k ON c.id=k.check_id JOIN test_file_keys t ON t.worktree_id=k.worktree_id AND t.project=c.project AND t.path=c.test_path LEFT JOIN results r ON r.check_id=c.id AND r.key=t.key WHERE c.kind='test' AND k.worktree_id=? AND c.test_path=?"
        rows=[dict(r) for r in db.execute(sql,(status['worktreeId'],self.path))];db.close();assert len(rows)==1,rows
        env={**self.env,'PROBE_PLAIN':'1'}
        args=['node','--test','--test-reporter=tap',self.path] if self.runner=='nodeTest' else ['node','node_modules/vitest/vitest.mjs','run','--config','vitest.config.mjs',self.path]
        hashes={n:hashlib.sha256((self.root/n).read_bytes()).hexdigest() for n in [self.path,'source.mjs','squeal.config.json','vitest.config.mjs','package.json','package-lock.json']}
        p=run(args,self.root,env);text=re.sub(r'\x1b\[[0-9;]*m','',p['out']+p['err']);executed=bool(re.search(r'# tests 1\b|Test Files\s+1\s+(passed|failed)',text));wanted='pass' if p['code']==0 else 'fail';row=rows[0];file=status['selection']['testFiles'][0]
        match=p['code'] in [0,1] and executed and file['verdict']==row['outcome']==row['result_outcome']==wanted and file['state']==row['validity']=='current' and bool(row['key'])
        emit(type='comparison',fixture=self.label,phase=phase,stored=row,status=status,plain=p,hashes=hashes,edit_at_us=self.edited_at,match=bool(match));assert match,(row,file,p)
    def setup(self):
        assert self.cli('start')['code']==0
        assert self.cli('run','--all','--force','--wait','120000',timeout=150)['code']==0
        d=self.settle('pass',60);self.compare('baseline',d)
        for s in self.sessions:self.hook('session-start',s)
        self.pair(self.sessions)
        for s in self.sessions:self.hook('user-prompt-submit',s)
    def drain(self,calls,good,sessions):
        count=recoveries if good else failures;end=time.monotonic()+12;poll=0
        while time.monotonic()<end:
            d=self.snapshot();files=d.get('selection',{}).get('testFiles',[])
            current=d.get('selection',{}).get('complete') and len(files)==1 and files[0]['state']=='current' and files[0]['verdict']==('pass' if good else 'fail')
            if current and all(count(calls,s)>=1 for s in sessions):break
            for s in sessions:calls.append(self.hook('post-tool-use',s))
            if self.groups and poll%4==0:
                # A required group has a one-turn hold budget. A later real
                # turn must ask for the final key after churn invalidated it.
                if poll>=4:
                    for s in sessions:calls.append(self.hook('user-prompt-submit',s))
                calls.extend(self.pair(sessions))
            poll+=1;time.sleep(.2)
        for s in sessions:calls.extend([self.hook('post-tool-use',s),self.hook('post-tool-use',s)])
        calls.extend(self.pair(sessions))
    def save(self):
        (self.out/'calls.json').write_text(json.dumps(self.calls))
        if self.runlog.exists():shutil.copy2(self.runlog,self.out/'executions.jsonl')
        common=self.root/'.git/squeal';(self.out/'logs.json').write_text(json.dumps({str(p.relative_to(common)):p.read_text(errors='replace') for p in common.rglob('*.log')}))
        db=common/'store.sqlite'
        if db.exists():
            src=sqlite3.connect(db);dst=sqlite3.connect(self.out/'store.sqlite');src.backup(dst);dst.close();src.close()
    def finish(self):
        self.gate.unlink(missing_ok=True);self.save()
        for s in self.sessions:self.hook('session-end',s)
        self.cli('stop','--until-start')

def churn(tag,runner,groups,rounds):
    f=Fixture(tag,runner,groups);errors=[]
    try:
        f.setup()
        for i in range(rounds):
            scenario=i%3;sessions=f.sessions if scenario==2 else f.sessions[:1];interval=[.02,.05,.1,.2][i%4];duration=.5
            for s in sessions:f.hook('user-prompt-submit',s)
            f.edit(False,'break'+str(i));calls=[];churned=[]
            def edits():
                until=time.monotonic()+duration;n=0
                while time.monotonic()<until:
                    f.edit(False,'break'+str(i),n);churned.append(dict(at_us=f.edited_at,nonce=n));n+=1;time.sleep(interval)
            t=threading.Thread(target=edits);t.start();calls.extend(f.pair(sessions,scenario==1));t.join()
            first=list(calls)
            f.drain(calls,False,sessions);d=f.settle('fail',30);f.compare('break'+str(i),d)
            counts={s:failures(calls,s) for s in sessions};unavailable=sum('hook unavailable' in x['out']+x['err'] for x in first)
            emit(type='round',fixture=f.label,round=i,scenario=scenario,interval_s=interval,edits=churned,stops=first,later=calls[len(first):],owed=len(sessions),failure_counts=counts,unavailable=unavailable,lost=sum(v==0 for v in counts.values()),duplicate=sum(max(0,v-1) for v in counts.values()))
            if any(v!=1 for v in counts.values()):errors.append(dict(round=i,counts=counts))
            for s in sessions:f.hook('user-prompt-submit',s)
            f.edit(True,'repair'+str(i));calls=f.pair(sessions);f.drain(calls,True,sessions);d=f.settle('pass',30);f.compare('repair'+str(i),d)
            got={s:recoveries(calls,s) for s in sessions};emit(type='repair',fixture=f.label,round=i,recovery_counts=got,calls=calls)
            if any(v!=1 for v in got.values()):errors.append(dict(repair=i,counts=got))
        emit(type='executed',fixture=f.label,rounds=rounds,comparisons=1+2*rounds,errors=errors)
        assert not errors,errors
    finally:f.finish()

def bounded(tag,runner,groups):
    f=Fixture(tag,runner,groups,wait_ms=500,label='bound')
    try:
        f.setup();s=f.sessions[0]
        f.hook('user-prompt-submit',s)
        owned=[]
        for entry in P.Path('/proc').iterdir():
            if not entry.name.isdigit():continue
            try:
                env=(entry/'environ').read_bytes().split(b'\0');cmd=(entry/'cmdline').read_bytes().split(b'\0')
                if ('PROBE_EXECUTIONS='+str(f.runlog)).encode() in env and cmd and 'node' in P.Path(cmd[0].decode()).name:owned.append(int(entry.name))
            except (OSError,ValueError,UnicodeError):pass
        assert owned,'no owned runner hosts found'
        for pid in owned:os.kill(pid,signal.SIGSTOP)
        f.edit(False,'held-host');began=time.monotonic()
        def resume():
            time.sleep(4)
            for pid in owned:
                try:os.kill(pid,signal.SIGCONT)
                except ProcessLookupError:pass
        release=threading.Thread(target=resume);release.start()
        try:calls=f.pair([s]);elapsed=time.monotonic()-began
        finally:
            release.join()
            for pid in owned:
                try:os.kill(pid,signal.SIGCONT)
                except ProcessLookupError:pass
        emit(type='bound',fixture=f.label,pids=owned,held_s=4,elapsed_s=elapsed,calls=calls)
        assert elapsed<4,'Stop exceeded the held-runner interval'
        f.drain(calls,False,[s]);f.compare('held-host-failure',f.settle('fail',30))
        assert failures(calls,s)==1, calls
        f.hook('user-prompt-submit',s);f.gate.write_text('held')
        f.edit(True,'held-repair');before=f.pair([s]);before.append(f.hook('post-tool-use',s))
        emit(type='unconfirmed-repair',fixture=f.label,calls=before,recoveries=recoveries(before,s))
        assert recoveries(before,s)==0,'unconfirmed pass was told'
        f.gate.unlink();f.drain(before,True,[s]);f.compare('confirmed-repair',f.settle('pass',30));assert recoveries(before,s)==1,before
        f.hook('user-prompt-submit',s);assert f.cli('stop','--until-start')['code']==0
        began=time.monotonic();ended=f.pair([s]);elapsed=time.monotonic()-began
        emit(type='ended',fixture=f.label,elapsed_s=elapsed,calls=ended)
        assert elapsed<4,'ended engine Stop exceeded handoff limit'
        emit(type='executed',fixture=f.label,comparisons=3,errors=[])
    finally:f.finish()

def during_wait(tag,runner):
    f=Fixture(tag,runner,True,wait_ms=1500,label='during-wait')
    owned=[]
    try:
        f.setup();s=f.sessions[0];f.hook('user-prompt-submit',s)
        f.gate.write_text('keep current run unfinished');f.edit(False,'active-wait')
        began=time.monotonic()
        with cf.ThreadPoolExecutor(max_workers=1) as pool:
            task=pool.submit(f.pair,[s]);limit=began+5
            while time.monotonic()<limit:
                entries=[json.loads(x) for x in f.runlog.read_text().splitlines()] if f.runlog.exists() else []
                active=[x for x in entries if x['token']=='active-wait']
                if active:break
                time.sleep(.02)
            assert active,'required group never started'
            time.sleep(max(0,began+1.3-time.monotonic()))
            for entry in P.Path('/proc').iterdir():
                if not entry.name.isdigit():continue
                try:
                    env=(entry/'environ').read_bytes().split(b'\0');cmd=(entry/'cmdline').read_bytes().split(b'\0')
                    if ('PROBE_EXECUTIONS='+str(f.runlog)).encode() in env and cmd and 'node' in P.Path(cmd[0].decode()).name:owned.append(int(entry.name))
                except (OSError,ValueError,UnicodeError):pass
            assert owned
            for pid in owned:os.kill(pid,signal.SIGSTOP)
            f.edit(False,'withdrawn-during-wait');edit_s=time.monotonic()-began
            calls=task.result(timeout=12);elapsed=time.monotonic()-began
            emit(type='during-wait',fixture=f.label,wait_ms=1500,active=active,edit_s=edit_s,elapsed_s=elapsed,calls=calls,pids=owned)
            assert elapsed<4.2,'original wait plus bounded retry was exceeded'
            time.sleep(max(0,began+4-time.monotonic()))
        for pid in owned:
            try:os.kill(pid,signal.SIGCONT)
            except ProcessLookupError:pass
        owned=[];f.gate.unlink()
        f.drain(calls,False,[s]);f.compare('after-held-active-wait',f.settle('fail',30))
        emit(type='after-active-wait',fixture=f.label,failure_counts={s:failures(calls,s)},calls=calls)
        assert failures(calls,s)==1,calls
        emit(type='executed',fixture=f.label,comparisons=2,errors=[])
    finally:
        for pid in owned:
            try:os.kill(pid,signal.SIGCONT)
            except ProcessLookupError:pass
        f.finish()

if __name__=='__main__':
    errors=[]
    for tag in ['base','head','fixed']:
        try:
            if len(sys.argv)>4 and sys.argv[4]=='during':during_wait(tag,sys.argv[1])
            elif len(sys.argv)>4 and sys.argv[4]=='bound':bounded(tag,sys.argv[1],sys.argv[2]=='yes')
            else:churn(tag,sys.argv[1],sys.argv[2]=='yes',int(sys.argv[3]))
        except Exception as e:
            import traceback
            errors.append(repr(e));emit(type='probe_error',tag=tag,error=repr(e),trace=traceback.format_exc())
    assert not errors,errors
