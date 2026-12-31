import os,subprocess as sp,sys,time,json,shutil,traceback,statistics,sqlite3,random,re
from pathlib import Path as P
from concurrent.futures import ThreadPoolExecutor
now=time.monotonic
sleep=time.sleep
src=P.cwd();bin=src/'rust/target/debug/squeal';side=sys.argv[1];tmp=P(os.environ['TMPDIR'])/side;tmp.mkdir(mode=0o700)
print('PIN',side,sp.check_output(['git','rev-parse','HEAD'],text=True).strip(),sp.check_output([bin,'--version'],text=True).strip(),sp.check_output(['node','-v'],text=True).strip())
reason='could not list its test files';err='bad-config-sun';red='regression-lemon';good="export default {test:{include:['v.test.mjs'],cache:false}};"
events={'s':('session-start','SessionStart'),'t':('post-tool-batch','PostToolBatch'),'x':('post-tool-use','PostToolUse'),'p':('user-prompt-submit','UserPromptSubmit'),'e':('stop','Stop'),'w':('waiter','Stop'),'r':('pre-tool-use','PreToolUse'),'a':('session-start','SubagentStart')}
errors=[]
class R:
 def __init__(self,k,name):
    self.k=k;self.name=name;self.h=tmp/name;self.h.mkdir(mode=0o700);self.r=self.h/'r';self.r.mkdir();self.env=dict(PATH=os.environ['PATH'],HOME=str(self.h),XDG_RUNTIME_DIR=str(self.h),TMPDIR=str(self.h),GIT_NO_REPLACE_OBJECTS='1',CLAUDE_CODE_SESSION_ATTENDED='1',SQUEAL_WAITER_TIMEOUT_MS='6500');self.m=self.r/'node_modules';self.m.mkdir();self.ph='init';self.records=[];self.path='v.test.mjs' if k=='v' else 'n.spec.mjs';self.node=self.m/'own';self.put('.gitignore','node_modules/\n');self.put('package.json','{"type":"module"}')
    config={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'complexity':{'enabled':False},'nodeTest':[{'name':'app','include':['b.spec.mjs']}]}
    if k=='v':
        for n in ('vitest','@vitest'):(self.m/n).symlink_to((src/'node_modules'/n).resolve(strict=True))
    else:config['nodeTest'].append({'name':'projectN','node':'./node_modules/own','include':[self.path]})
    self.put('squeal.config.json',json.dumps(config));self.repair();self.write();self.write(b=True);self.git('init -qb main');self.git('config user.name Test');self.git('config user.email test@example.org');self.git('add .');self.git('commit -qm init');self.git('branch previous')
 def git(self,s):sp.run(['git',*s.split()],env=self.env,cwd=self.r,check=True)
 def put(self,n,s):
    t=self.h/'new';t.write_text(s);t.replace(self.r/n)
 def write(self,bad=False,b=False,suffix=''):
    lib='vitest' if self.k=='v' and not b else 'node:test';body="throw Error('"+red+"')" if bad else ''
    self.put('b.spec.mjs' if b else self.path,"import {test} from '"+lib+"';test('"+('beside' if b else 'target')+"',()=>{"+body+"});\n"+suffix)
 def repair(self):
    if self.k=='v':self.put('vitest.config.mjs',good)
    else:self.node.symlink_to(shutil.which('node'))
 def lose(self,msg=err):
    if self.k=='v':self.put('vitest.config.mjs',"throw Error('"+msg+"');"+good)
    else:self.node.unlink()
 def run(self,s,payload='',timeout=40,env=None):
    t=now();a=sp.run([bin,*s.split()],input=payload,cwd=self.r,env=env or self.env,timeout=timeout,capture_output=True,text=True);return a.returncode,a.stdout+a.stderr,round(1000*(now()-t),2)
 def runshow(self,s):
    c,o,d=self.run(s);print('CLI',side,self.name,self.ph,s,c,d,o[:710].replace('\n','|'));return c,o
 def status(self):
    c,o,d=self.run('status --json');return json.loads(o)
 def see(self,down=True):
    t=now()
    while True:
        j=self.status();f=j.get('failedRunners');
        if bool(f)==down or now()-t>20:break
        sleep(.22)
    print('STATE',side,self.name,self.ph,round(now()-t,2),j.get('revision'),j.get('testFileCounts'),str(f)[:400]);assert bool(f)==down,(down,str(j)[:800]);sleep(.35)
 def wait(self,c=0,b=False):
    code,o=self.runshow('status --wait 20000 '+('b.spec.mjs' if b else self.path));assert code==c and (c!=1 or red in o),o[:700]
 def warm(self):
    c,o=self.runshow('warmup');assert c==0,o[:1100];self.wait();self.wait(b=True);sleep(.45)
 def hook(self,sid,event,child=False,source='startup',show=True,read=False,timeout=14):
    harness='codex' if sid[0]=='x' else 'claude-code';e='x' if harness=='codex' and event=='t' else event;cmd,n=events[e];tool='Read' if child or read else 'Edit';args=dict(file_path=str(self.r/self.path));obj=dict(cwd=str(self.r),session_id=sid,hook_event_name=n)
    if event=='s':obj.update(source=source)
    if event=='p':obj.update(prompt='continue')
    if event in 'ew':obj.update(stop_hook_active=False)
    if e=='t':obj.update(tool_calls=[dict(tool_name=tool,tool_input=args)])
    if e in 'xr':obj.update(tool_name=tool,tool_input=args)
    if child:obj.update(agent_id='child',agent_type='general')
    c,o,d=self.run('hook '+harness+' '+cmd,json.dumps(obj),timeout);self.records.append((self.ph,sid+('/child' if child else ''),event,c,d,o));
    if show and (o or c or event!='t'):print('HOOK',side,self.name,self.ph,sid+('/child' if child else ''),event,c,d,o[:1450].replace('\n','|'))
    return o
 def start(self,sid):
    self.hook(sid,'s');self.hook(sid,'p');self.hook(sid,'t');self.hook(sid,'t')
 def cycle(self,sid,ev='tttept'):
    return ''.join(self.hook(sid,a) for a in ev)
 def counts(self):
    for ph,who in dict.fromkeys((ph,s) for ph,s,*_ in self.records):
        rows=[(e,c,d,o) for p,s,e,c,d,o in self.records if (p,s)==(ph,who)];out=''.join(o for _,_,_,o in rows);print('SUM',side,self.name,ph,who,len(rows),'cause',out.count(reason),'runner',out.count('No test of it runs'),'red',out.count(red),'pass',out.count('FAIL -> PASS'),'events',','.join(str(e)+':'+str(c) for e,c,d,o in rows if o))
 def close(self):self.counts();print('STOP',self.name,self.run('stop')[0])
def first(k):
 r=R(k,k)
 try:
    r.warm();ids=['cc','xx','cs','xp'];
    for who in ids:r.start(who)
    r.ph='broken';r.lose();r.see()
    for who in ids:r.cycle(who,{'cs':'ettpt','xp':'pttet'}.get(who,'ttt'+('ewpt' if who=='cc' else 'ept')))
    r.ph='repair';r.repair();r.write(suffix='//restored');r.see(False);r.wait()
    for who in ids:r.cycle(who,'tt')
    r.ph='fail';r.write(True);r.wait(1);sleep(.6)
    for who in ids:r.cycle(who,'tttept')
    r.ph='again';r.lose();r.write(True,suffix='//again');r.see()
    for who in ids:r.cycle(who,'tttept')
    r.ph='clean';r.repair();r.write();r.see(False);r.wait();sleep(.4)
    for who in ids:r.cycle(who,'tt')
    r.ph='pending';r.put('b.spec.mjs',"import t from 'node:test';import fs from 'node:fs';t('beside',async()=>{fs.writeFileSync('../running','');while(!fs.existsSync('../go'))await new Promise(r=>setTimeout(r,20))});")
    for _ in range(90):
        if (r.h/'running').exists():break
        sleep(.07)
    print('GATE', (r.h/'running').exists());r.cycle('cc','tte');r.ph='waiter'
    with ThreadPoolExecutor(1) as pool:
        f=pool.submit(r.hook,'cc','w');sleep(.65);print('PARKED',not f.done());r.lose();r.write(suffix="//lost");r.see();f.result()
    (r.h/'go').touch();r.wait(b=True);r.cycle('cc','pttt')
 finally:(r.h/'go').touch();r.close()
def mixed(k):
 r=R(k,k+'m');
 try:
    r.warm();ids=['ca','xa'];
    for who in ids:r.start(who)
    r.hook('ca','a',child=True);r.hook('ca','r',child=True);r.hook('ca','t',child=True)
    for sid in ids:
        r.ph='quiet';j=r.status();db=r.r/'.git/squeal/store.sqlite';c=sqlite3.connect('file:'+str(db)+'?mode=ro',uri=True)
        stats=lambda:(c.execute('select count(*) from runs').fetchone()[0],r.status()['revision'])
        start=stats();q=len(r.records)
        for i in range(60):r.hook(sid,'t',show=False,read=True)
        rows=r.records[q:];ds=sorted(row[4] for row in rows);print('TIMES',side,k,sid,len(rows),sum(bool(row[5]) for row in rows),ds[0],statistics.median(ds),ds[56],ds[-1],start,stats());c.close()
    for mode in ('downRed','upGreen','down','upRed','downGreen','up'):
        r.ph=mode;t=now();
        if 'down' in mode:r.lose()
        else:r.repair()
        if mode.endswith('Red'):r.write(True,b=True)
        elif mode.endswith('Green'):r.write(False,b=True)
        else:r.write(False,b=True,suffix='//'+mode)
        print('PAIR',side,k,mode,round((now()-t)*1000,1));r.see('down' in mode);r.wait(int(mode.endswith('Red')),b=True);sleep(.42)
        if mode=='downRed':
            for i in range(3):r.hook('ca','r',child=True);r.hook('ca','t',child=True)
        if mode=='down':
            for s in ['cl','xl']:r.start(s)
        for s in ids:r.cycle(s,'ttpt')
        if mode=='down':
            r.ph='resume'
            for s in ids:r.hook(s,'s',source='resume');r.cycle(s,'ttpt')
            ids.extend(['cl','xl'])
    if k=='v':
        for j,cause in enumerate(['sun','sun','rain','rain','sun','rain','sun']):
            r.ph='alternate'+str(j);r.lose('bad-config-'+cause);sleep(.8);r.see();r.cycle('ca','tt')
        r.ph='switch';r.git('add .');r.git('commit -qm broken');sleep(.5);r.cycle('ca','tt');r.git('switch previous');r.see(False);r.wait();r.cycle('ca','tt');r.git('switch main');r.see();r.cycle('ca','tt')
 finally:r.close()
def walk(seed):
 r=R('v','w'+str(seed));rng=random.Random(seed);sid='xwalk' if seed%2 else 'cwalk'
 try:
    r.warm();r.start(sid);down=bad=False;actions=['break','fix','fail','pass','tool','end','prompt']*2;rng.shuffle(actions);wrong=0
    for i,op in enumerate(actions):
        r.ph=str(i)+op;old=(down,bad);t=now()
        if op in ['break','fix']:
            down=op=='break'
            if old[0]!=down:
                if down:r.lose()
                else:r.repair()
                r.see(down)
        if op in ['fail','pass']:
            bad=op=='fail'
            if old[1]!=bad:r.write(bad,b=True);r.wait(int(bad),b=True);sleep(.4)
        expected=(int(not old[0] and down),int(not old[1] and bad),int(old[1] and not bad))
        seq={'tool':'t','end':'ep','prompt':'p'}.get(op,rng.choice(['t','ep','p']))+'tt';o=r.cycle(sid,seq);got=(o.count('No test of it runs'),o.count(red),o.count('FAIL -> PASS'));wrong+=int(got!=expected)
        print('STEP',seed,i,op,seq,down,bad,expected,got,'OK' if got==expected else 'CHECK')
    print('WALK',seed,'wrong',wrong)
 finally:r.close()
for fn,arg in [(first,'n'),(mixed,'v'),(mixed,'n')]+([(walk,n) for n in range(12761,12767)] if side=='head' else []):
 try:fn(arg)
 except Exception:errors.append((fn.__name__,arg));traceback.print_exc()
print('ERRORS',side,errors)
