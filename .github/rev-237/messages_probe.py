#!/usr/bin/env python3
"""Measured B/D probes. Base and head run in turn in one job."""
from __future__ import annotations
import json, os, pathlib, re, shutil, sqlite3, subprocess, tempfile, time, traceback
from typing import Any
W=pathlib.Path(os.environ['GITHUB_WORKSPACE']); RUNNER=os.environ['PROBE_RUNNER']; CASE=os.environ['PROBE_CASE']; ROUNDS=int(os.environ.get('PROBE_ROUNDS','1')); OFFSET=4*int(os.environ.get('PROBE_OFFSET','0')); MODE=os.environ.get('PROBE_MODE','pilot'); NODE=shutil.which('node') or 'node'
OUT=W/'evidence'; OUT.mkdir(exist_ok=True)

def emit(row):
    p=OUT/f"messages-{CASE}-{RUNNER}-{MODE}.jsonl"
    with p.open('a') as f:f.write(json.dumps(row,sort_keys=True,default=str)+'\n')
    print(json.dumps(row,sort_keys=True,default=str),flush=True)

def cmd(args,cwd,env,timeout=120,stdin=None):
    t=time.monotonic()
    current_token={}
    try:
        p=subprocess.run([str(x) for x in args],cwd=cwd,env=env,input=stdin,text=True,capture_output=True,timeout=timeout)
        return {'args':[str(x) for x in args],'exit':p.returncode,'stdout':p.stdout,'stderr':p.stderr,'seconds':time.monotonic()-t}
    except subprocess.TimeoutExpired as e:return {'args':[str(x) for x in args],'exit':None,'stdout':e.stdout or '','stderr':e.stderr or '','seconds':time.monotonic()-t,'timeout':True}

def text_of(reply):
    try:v=json.loads(reply.get('stdout',''))
    except Exception:return str(reply.get('stdout',''))
    out=[]
    def walk(x,k=''):
        if isinstance(x,dict):
            for a,b in x.items():
                if a in ('additionalContext','reason','news') and isinstance(b,str):out.append(b)
                else:walk(b,a)
        elif isinstance(x,list):
            for a in x:walk(a,k)
    walk(v); return '\n'.join(out)

def events(text,paths):
    out={}; wanted=set(paths)
    for line in text.splitlines():
        m=re.match(r'^\s*(FAIL|PASS)\s+(?:\[[^\]]+\]\s+)?(tests/\S+?\.test\.mjs)\b',line)
        if m and m.group(2) in wanted: out[m.group(2)]='failure' if m.group(1)=='FAIL' else 'recovery'
    unnamed=sum(int(m.group(1)) for line in text.splitlines() if (m:=re.match(r'^\s*PASS\s+(\d+) checks? recovered\b',line)))
    if unnamed: out['__unnamed_recovery__']=unnamed
    return out

def poll(fn,seconds,label):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        x=fn()
        if x:return x
        time.sleep(.05)
    raise RuntimeError('timeout '+label)

def judge_session(hooks, session, plain, changed_steps):
    last={}; last_token={}; failures=set(); duplicates=[]
    for item in hooks:
        if item.get('session')!=session: continue
        reply=item.get('reply',item)
        ev=reply.get('events',{})
        for path,kind in ev.items():
            if path=='__unnamed_recovery__':
                if kind: last['__unnamed_recovery__']='recovery'
                continue
            token=item.get('token_snapshot',{}).get(path,changed_steps.get(item.get('step'),-1))
            if last.get(path)==kind and last_token.get(path)==token: duplicates.append(path)
            if kind=='failure': failures.add(path)
            last[path]=kind; last_token[path]=token
    wrong=[]
    unnamed=last.get('__unnamed_recovery__')=='recovery'
    for path,result in plain.items():
        if result.get('verdict')=='fail' and last.get(path)!='failure': wrong.append(path)
        if result.get('verdict')=='pass' and path in failures and last.get(path)!='recovery' and not unnamed: wrong.append(path)
    return {'last_event':last,'duplicates':duplicates,'wrong_last_word':sorted(set(wrong))}

def judgement_selfcheck():
    sample=[{'session':'s','step':0,'reply':{'events':{'tests/a.test.mjs':'failure'}}},
            {'session':'s','step':'drain','reply':{'events':{'tests/a.test.mjs':'failure'}}},
            {'session':'s','step':2,'reply':{'events':{}}},
            {'session':'s','step':'drain','reply':{'events':{}}}]
    sample[2]['reply']['events']={'tests/b.test.mjs':'failure','tests/d.test.mjs':'failure'}
    sample[3]['reply']['events']={'tests/b.test.mjs':'recovery'}
    got=judge_session(sample,'s',{'tests/a.test.mjs':{'verdict':'fail'},'tests/b.test.mjs':{'verdict':'pass'},'tests/c.test.mjs':{'verdict':'fail'},'tests/d.test.mjs':{'verdict':'pass'}},{0:0,'drain':0,2:1})
    assert got['duplicates']==['tests/a.test.mjs'] and got['wrong_last_word']==['tests/c.test.mjs','tests/d.test.mjs']

class Fixture:
    def __init__(self,version,label,n):
        self.version=version; self.tmp=pathlib.Path(tempfile.mkdtemp(prefix=f'r237-{CASE}-{version}-{RUNNER}-{label}-')); self.root=self.tmp/'repo'; self.root.mkdir(); (self.root/'tests').mkdir(); (self.root/'src').mkdir(); self.control=self.tmp/'control'; self.control.mkdir(); self.runs=self.control/'runs.jsonl'; self.env=dict(os.environ); self.env.update(HOME=str(self.tmp/'home'),XDG_RUNTIME_DIR=str(self.tmp/'runtime'),SQUEAL_RUNNER_HOST=str(W/'binaries'/version/'dist/cli/squeal.mjs'),GIT_NO_REPLACE_OBJECTS='1',PROBE_CONTROL=str(self.control)); pathlib.Path(self.env['XDG_RUNTIME_DIR']).mkdir(mode=0o700); self.bin=W/'binaries'/version/'squeal'; self.children=[]; self.n=n
        for k in ('GH_TOKEN','GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN'):self.env.pop(k,None)
    def write(self,path,text):p=self.root/path; p.parent.mkdir(parents=True,exist_ok=True); p.write_text(text)
    def run(self,args,timeout=120,stdin=None):return cmd(args,self.root,self.env,timeout,stdin)
    def git(self,*args):
        r=self.run(['git',*args])
        if r.get('exit')!=0: raise RuntimeError({'git_failed':r})
        return r
    def cli(self,*args,timeout=120,stdin=None):return self.run([self.bin,*args],timeout,stdin)
    def hook(self,session,edited=False,path=None,event='PostToolBatch',entry='post-tool-batch',active=False):
        packet={'session_id':session,'hook_event_name':event,'cwd':str(self.root),'tool_calls':[{'tool_name':'Edit','path':path or 'src/m0.mjs'}] if edited else [{'tool_name':'Bash','command':'git status'}]}
        if event=='Stop':packet['stop_hook_active']=active
        r=self.cli('hook','claude-code',entry,stdin=json.dumps(packet),timeout=20); r['text']=text_of(r); r['events']=events(r['text'],[]); return r
    def start_hook(self,session):
        return self.cli('hook','claude-code','session-start',stdin=json.dumps({'session_id':session,'hook_event_name':'SessionStart','cwd':str(self.root),'source':'startup'}),timeout=20)
    def status(self,wait=None):
        a=[self.bin,'status','--json'];
        if wait is not None:a += ['--wait',str(wait)]
        r=self.run(a,timeout=(wait/1000+45 if wait else 30))
        try:r['json']=json.loads(r['stdout'])
        except Exception:r['json']=None
        return r
    def states(self):
        db=self.root/'.git/squeal/store.sqlite'
        if not db.exists(): return {}
        with sqlite3.connect(f'file:{db}?mode=ro',uri=True,timeout=3) as c:
            c.row_factory=sqlite3.Row
            rows=c.execute("select c.test_path as path,k.outcome,k.validity,k.pending_phase from known_states k join checks c on c.id=k.check_id where c.kind='test'").fetchall()
        return {r['path']:{'path':r['path'],'verdict':r['outcome'],'state':r['validity'],'pending':r['pending_phase']} for r in rows}
    def plain(self,path):
        a=[NODE,'--test',path] if RUNNER=='node' else [NODE,self.root/'node_modules/vitest/vitest.mjs','run',path,'--maxWorkers=1']
        r=cmd(a,self.root,self.env,60); r['verdict']='pass' if r['exit']==0 else 'fail' if r['exit']==1 else 'unknown'; return r
    def plain_all(self):
        paths=[f'tests/t{i}.test.mjs' for i in range(self.n)]
        a=[NODE,'--test',*paths] if RUNNER=='node' else [NODE,self.root/'node_modules/vitest/vitest.mjs','run',*paths,'--maxWorkers=1']
        r=cmd(a,self.root,self.env,180); r['verdict']='pass' if r['exit']==0 else 'fail' if r['exit']==1 else 'unknown'; return r
    def commit_init(self):
        self.git('init','-qb','main'); self.git('add','-A'); self.git('-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','fixture')
    def close(self):
        for p in self.children:
            if p.poll() is None:p.terminate()
        try:self.cli('stop','--until-start',timeout=30)
        except Exception:pass
        shutil.rmtree(self.tmp,ignore_errors=True)

def test_source(module,lazy,gate=None,path='x'):
    if RUNNER=='vitest': imp='' if lazy else f"import * as mod from '../src/{module}.mjs';"; head="import {test,expect} from 'vitest';"
    else: imp='' if lazy else f"import * as mod from '../src/{module}.mjs';"; head="import test from 'node:test'; import assert from 'node:assert/strict';"
    assertion='expect(mod.value).toBe(1)' if RUNNER=='vitest' else 'assert.equal(mod.value,1)'
    wait=f"while(fs.existsSync('{gate}'))await new Promise(r=>setTimeout(r,10));" if gate else ''
    load=f"const mod=await import('../src/{module}.mjs');" if lazy else ''
    return f"{head} import fs from 'node:fs'; {imp} test('probe',async()=>{{fs.appendFileSync(process.env.PROBE_CONTROL+'/runs.jsonl',JSON.stringify({{path:'{path}'}})+'\\n');{wait}{load}await new Promise(r=>setTimeout(r,{30+sum(map(ord,path))%171}));{assertion};}});\n"

def install_deps(f):
    (f.root/'.gitignore').write_text('node_modules/\n')
    template=pathlib.Path(os.environ.get('PROBE_TEMPLATE',str(W/'fixture-template')))/'node_modules'
    if RUNNER=='vitest': shutil.copytree(template,f.root/'node_modules',copy_function=os.link,dirs_exist_ok=True)

def b_fixture(version,label):
    f=Fixture(version,label,120); f.write('package.json','{"private":true,"type":"module"}\n'); cfg={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}
    if RUNNER=='node':cfg['nodeTest']=[{'name':'app','node':NODE,'include':['tests/*.test.mjs']}]
    else:cfg['vitest']={}; f.write('vitest.config.mjs',"export default {test:{include:['tests/*.test.mjs'],minWorkers:1,maxWorkers:1,fileParallelism:false}};\n")
    f.write('squeal.config.json',json.dumps(cfg))
    for i in range(120):f.write(f'src/m{i}.mjs','export const value=1;\n'); f.write(f'tests/t{i}.test.mjs',test_source(f'm{i}',False,path=f'tests/t{i}.test.mjs'))
    install_deps(f); f.commit_init(); return f

def marker_count(f):
    try:return len(f.runs.read_text().splitlines())
    except FileNotFoundError:return 0

def b_round(version,n):
    f=b_fixture(version,str(n)); a=f'B-{version}-{RUNNER}-{n}-A'; b=f'B-{version}-{RUNNER}-{n}-B'; hooks=[]; steps=[]
    plan=[('break',[0],0),('repair',[0],1),('break',[0],2),('break',[1,2],3),('repair',[1],4),('break',[3],5),('repair',[0],6),('break',[4,5],7)]
    try:
        initial_plain=f.plain_all()
        if initial_plain['verdict']!='pass': raise RuntimeError({'initial_plain_not_green':initial_plain})
        start=f.cli('start',timeout=60); starts=[f.start_hook(a),f.start_hook(b)]; began=time.monotonic();
        for idx,(action,targets,_) in enumerate(plan):
            changed=[]
            for i in targets:
                val=str(2 if action=='break' and idx==2 else (0 if action=='break' else 1)); f.write(f'src/m{i}.mjs',f'export const value={val};\n'); changed.append(f'tests/t{i}.test.mjs')
                current_token[f'tests/t{i}.test.mjs']=idx
            before=f.states(); count_before=marker_count(f); t0=time.monotonic(); all_paths=[f'tests/t{i}.test.mjs' for i in range(120)]
            ha=f.hook(a,True,f'src/m{targets[0]}.mjs'); ha['events']=events(ha['text'],all_paths); hooks.append({'step':idx,'session':a,'reply':ha,'token_snapshot':dict(current_token)})
            if idx%2==1:
                hb=f.hook(b,False); hb['events']=events(hb['text'],all_paths); hooks.append({'step':idx,'session':b,'reply':hb,'token_snapshot':dict(current_token)})
            steps.append({'step':idx,'action':action,'paths':changed,'before':before,'after_hook':f.states(),'result_count_before':sum(x.get('state')=='current' for x in before.values()),'result_count_after':sum(x.get('state')=='current' for x in f.states().values()),'runs_before':count_before,'runs_after':marker_count(f),'elapsed':time.monotonic()-t0})
            time.sleep(max(0,0.75-(time.monotonic()-t0)))
        stored_at_stop=f.states(); all_paths=[f'tests/t{i}.test.mjs' for i in range(120)]
        standing=[p for p,r in stored_at_stop.items() if r.get('verdict')=='fail']
        told_at_stop={p:any(h['session']==a and h['reply'].get('events',{}).get(p)=='failure' for h in hooks) for p in standing}
        untold=[p for p in standing if not told_at_stop[p]]
        stops=[]
        for active in (False,True,True,True,True):
            s=f.hook(a,event='Stop',entry='stop',active=active); s['events']=events(s['text'],all_paths); hooks.append({'step':'stop_beside','session':a,'reply':s,'token_snapshot':dict(current_token)}); s['decision_block']=('"decision":"block"' in s.get('stdout','') or '"decision": "block"' in s.get('stdout','')); stops.append(s)
            if not s['decision_block']:break
        # Continue hooks until the first pass has settled, and three extra rounds.
        quiet_rounds=0
        settled=False
        for j in range(120):
            ha=f.hook(a); ha['events']=events(ha['text'],all_paths); hooks.append({'step':'drain','session':a,'reply':ha,'token_snapshot':dict(current_token)})
            if j%2==0:
                hb=f.hook(b); hb['events']=events(hb['text'],all_paths); hooks.append({'step':'drain','session':b,'reply':hb,'token_snapshot':dict(current_token)})
            states=f.states(); settled=len(states)==120 and all(x.get('state')=='current' for x in states.values())
            quiet_rounds=quiet_rounds+1 if settled else 0
            if quiet_rounds>=3:break
            time.sleep(1)
        changed_paths=sorted({p for e in steps for p in e['paths']}); other_paths=[f'tests/t{i}.test.mjs' for i in range(120) if f'tests/t{i}.test.mjs' not in changed_paths]
        final_plain={p:f.plain(p) for p in changed_paths}; bulk=f.run(([NODE,'--test',*other_paths] if RUNNER=='node' else [NODE,f.root/'node_modules/vitest/vitest.mjs','run',*other_paths,'--maxWorkers=1']),timeout=120); bulk['verdict']='pass' if bulk['exit']==0 else 'fail' if bulk['exit']==1 else 'unknown'; final_plain.update({p:bulk for p in other_paths})
        stored=f.states()
        stop_end=f.hook(a,event='Stop',entry='stop',active=False)
        standing=[p for p,v in final_plain.items() if v['verdict']=='fail']
        told_a={p:sum(1 for h in hooks if h['session']==a and h['reply'].get('events',{}).get(p)=='failure') for p in standing}
        untold=[p for p in standing if told_a[p]==0]
        stops=[]
        for active in (False,True,True,True,True):
            s=f.hook(a,event='Stop',entry='stop',active=active); s['decision_block']=('"decision":"block"' in s.get('stdout','') or '"decision": "block"' in s.get('stdout','')); stops.append(s)
            if not s['decision_block']:break
        changed_steps={i:i for i in range(len(plan))}; changed_steps['drain']=len(plan)
        judged={s:judge_session(hooks,s,final_plain,changed_steps) for s in (a,b)}
        return {'case':'B','version':version,'runner':RUNNER,'round':n,'start':start,'session_starts':starts,'steps':steps,'hooks':hooks,'stored':stored,'plain':final_plain,'stop_beside':{'stored':stored_at_stop,'untold':untold,'poll':stops},'stop_end':stop_end,
          'computed':{'result_counts':[x['result_count_after'] for x in steps],'stored_matches_plain':all(stored.get(p,{}).get('verdict')==v['verdict'] for p,v in final_plain.items()),'standing_failures':standing,'untold_at_stop':untold,'stop_held_iff_untold':bool(stops and stops[0]['decision_block'])==bool(untold),'settled':settled,'judged':judged,'wrong_last_word':{s:v['wrong_last_word'] for s,v in judged.items() if v['wrong_last_word']},'duplicates':{s:v['duplicates'] for s,v in judged.items() if v['duplicates']},'parser_samples':[h['reply']['text'] for h in hooks if h['reply'].get('text')][:3],'hooks_under_1_8s':all(h['reply'].get('seconds',99)<=1.8 for h in hooks+[{'reply':x} for x in stops+[stop_end]])}}
    finally:
        f.close()

def d_fixture(version,label):
    f=Fixture(version,label,40); f.write('package.json','{"private":true,"type":"module"}\n'); cfg={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}
    if RUNNER=='node':cfg['nodeTest']=[{'name':'app','node':NODE,'include':['tests/*.test.mjs']}]
    else:cfg['vitest']={}; f.write('vitest.config.mjs',"export default {test:{include:['tests/*.test.mjs'],minWorkers:1,maxWorkers:1,fileParallelism:false}};\n")
    f.write('squeal.config.json',json.dumps(cfg))
    for i in range(40):f.write(f'src/m{i}.mjs','export const value=1; export const unchanged=0;\n')
    for i in range(40):f.write(f'tests/t{i}.test.mjs',test_source(f'm{i}',i<20,path=f'tests/t{i}.test.mjs'))
    for i in range(2600):f.write(f'tracked/f{i}.txt',f'{i}\n')
    install_deps(f); f.commit_init(); f.git('switch','-c','other')
    for i in range(2600):f.write(f'tracked/f{i}.txt',f'other-{i}\n')
    for i in range(3):f.write(f'src/m{i}.mjs','export const value=0; export const unchanged=0;\n')
    for i in range(3,6):f.write(f'src/m{i}.mjs','export const value=1; export const unchanged=1;\n')
    f.git('add','-A'); f.git('-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','other'); f.git('switch','main'); return f

def d_round(version,n):
    f=d_fixture(version,str(n)); session=f'D-{version}-{RUNNER}-{n}-A'
    try:
        initial_plain=f.plain_all()
        if initial_plain['verdict']!='pass': raise RuntimeError({'initial_plain_not_green':initial_plain})
        start=f.cli('start',timeout=60); start_hook=f.start_hook(session); main_run=f.cli('run','--all','--force','--wait','120000',timeout=150); before_runs=marker_count(f)
        f.git('switch','other'); switch=[]
        failures=[f'tests/t{i}.test.mjs' for i in range(3)]; switch_seen={}; switch_started=time.monotonic()
        for j in range(45):
            h=f.hook(session); h['session']=session; h['step']=j; h['events']=events(h['text'],[f'tests/t{i}.test.mjs' for i in range(40)]); switch.append(h); switch_seen.update({k:v for k,v in h['events'].items() if v=='failure'})
            if all(p in switch_seen for p in failures):break
            time.sleep(1)
        switch_seconds=time.monotonic()-switch_started if all(p in switch_seen for p in failures) else None
        wait_other=f.status(wait=60000); stored_other=f.states(); after_runs=marker_count(f)
        plain_other={f'tests/t{i}.test.mjs':f.plain(f'tests/t{i}.test.mjs') for i in range(40)}
        (f.root/'src/m0.mjs').write_text('export const value=1; export const unchanged=0;\n'); f.git('add','src/m0.mjs'); f.git('-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','repair m0'); repairs=[]; repair_seen={}; m0paths=['tests/t0.test.mjs']
        for j in range(45):
            h=f.hook(session,edited=(j==0),path='src/m0.mjs'); h['session']=session; h['step']=j; h['events']=events(h['text'],m0paths); repairs.append(h)
            repair_seen.update({k:v for k,v in h['events'].items() if v=='recovery'})
            if len([k for k in repair_seen if k != '__unnamed_recovery__']) + sum(h['events'].get('__unnamed_recovery__',0) for h in repairs) >= len(m0paths):break
            time.sleep(.5)
        plain_repair=dict(plain_other); plain_repair[m0paths[0]]=f.plain(m0paths[0])
        f.git('switch','main'); back=[]; back_seen={}; failed=[p for p,v in plain_other.items() if v['verdict']=='fail']
        for j in range(45):
            h=f.hook(session); h['session']=session; h['step']=j; h['events']=events(h['text'],failed); back.append(h)
            back_seen.update({k:v for k,v in h['events'].items() if v=='recovery'})
            expected_back=[p for p in failed if p not in m0paths]
            if len([k for k in back_seen if k != '__unnamed_recovery__']) + sum(h['events'].get('__unnamed_recovery__',0) for h in back) >= len(expected_back):break
            time.sleep(1)
        wait_main=f.status(wait=60000); stored_main=f.states(); plain_main={f'tests/t{i}.test.mjs':f.plain(f'tests/t{i}.test.mjs') for i in range(40)}
        return {'case':'D','version':version,'runner':RUNNER,'round':n,'start':start,'start_hook':start_hook,'main_run':main_run,'switch_hooks':switch,'status_other':wait_other,'stored_other':stored_other,'runs_before_wait':before_runs,'runs_after_wait':after_runs,'plain_other':plain_other,'plain_repair':plain_repair,'repair_hooks':repairs,'back_hooks':back,'status_main':wait_main,'stored_main':stored_main,'plain_main':plain_main,
          'computed':{'switch_events':[{"hook":i,"events":h.get('events',{}),'seconds':h.get('seconds')} for i,h in enumerate(switch)],'switch_untold_failures':[p for p in failures if p not in switch_seen],'switch_seconds_until_told':switch_seconds,'switch_hooks_until_told':len(switch) if all(p in switch_seen for p in failures) else None,'repair_untold':[] if len([k for k in repair_seen if k != '__unnamed_recovery__']) + sum(h['events'].get('__unnamed_recovery__',0) for h in repairs) >= len(m0paths) else ['<recovery>'],'back_untold':[] if len([k for k in back_seen if k != '__unnamed_recovery__']) + sum(h['events'].get('__unnamed_recovery__',0) for h in back) >= len([p for p in failed if p not in m0paths]) else ['<recovery>'],'repair_recovery_count':len([k for k in repair_seen if k != '__unnamed_recovery__']) + sum(h['events'].get('__unnamed_recovery__',0) for h in repairs),'back_recovery_count':len([k for k in back_seen if k != '__unnamed_recovery__']) + sum(h['events'].get('__unnamed_recovery__',0) for h in back),'other_last':judge_session(switch,session,plain_other,{}),'repair_last':judge_session(repairs,session,plain_repair,{}),'main_last':judge_session(back,session,plain_main,{}),'stored_other_matches_plain':all(stored_other.get(p,{}).get('verdict')==v['verdict'] for p,v in plain_other.items()),'stored_main_matches_plain':all(stored_main.get(p,{}).get('verdict')==v['verdict'] for p,v in plain_main.items()),'all_40_other':len(stored_other)==40,'all_40_main':len(stored_main)==40,'runs_after_status':after_runs-before_runs,'repair_events':repair_seen,'back_events':back_seen,'hook_limit_1_8s':all(h.get('seconds',99)<=1.8 for h in switch+repairs+back),'wrong_last_word':{phase:v['wrong_last_word'] for phase,v in [('other',judge_session(switch,session,plain_other,{})),('repair',judge_session(repairs,session,plain_repair,{})),('main',judge_session(back,session,plain_main,{}))] if v['wrong_last_word']},'duplicates':{phase:v['duplicates'] for phase,v in [('other',judge_session(switch,session,plain_other,{})),('repair',judge_session(repairs,session,plain_repair,{})),('main',judge_session(back,session,plain_main,{}))] if v['duplicates']}}}
    finally:f.close()

def main():
    judgement_selfcheck()
    rows=[]
    for local_n in range(1,ROUNDS+1):
        n=OFFSET+local_n
        versions=('base','head') if n % 2 else ('head','base')
        for version in versions:
            try: row=b_round(version,n) if CASE=='B' else d_round(version,n)
            except Exception as e:row={'case':CASE,'version':version,'runner':RUNNER,'round':n,'error':repr(e),'trace':traceback.format_exc()}
            rows.append(row);emit(row)
    if len(rows)!=2*ROUNDS or any('error' in r for r in rows):raise SystemExit(1)
if __name__=='__main__':main()
