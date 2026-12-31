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
import http.server,threading,tarfile,io
def install():
 r=R('v','i');buf=io.BytesIO()
 with tarfile.open(fileobj=buf,mode='w:gz') as tar:
    for name,b in [('package.json',json.dumps({'name':'testplug','type':'module','version':'1.0.0','main':'index.js'}).encode()),('index.js',b'export default true;')]:
        data=tarfile.TarInfo('package/'+name);data.size=len(b);tar.addfile(data,io.BytesIO(b))
 class Server(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        print('FETCH',side,self.path);sleep(19.3);self.send_response(200);self.send_header('Content-Length',str(len(buf.getvalue())));self.end_headers();self.wfile.write(buf.getvalue())
 with http.server.HTTPServer(('127.0.0.1',0),Server) as server:
    thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
    try:
        pkg={'name':'demo','type':'module','dependencies':{'vitest':'link:'+str((src/'node_modules/vitest').resolve()),'testplug':f'http://127.0.0.1:{server.server_port}/testplug-{side}.tgz'}}
        r.put('package.json',json.dumps(pkg));r.put('vitest.config.mjs',"import plugin from 'testplug';"+good);r.put('pnpm-workspace.yaml','minimumReleaseAge: 0\nblockExoticSubdeps: false\n')
        (r.m/'testplug').mkdir();r.put('node_modules/testplug/package.json','{"name":"testplug","version":"1.0.0","type":"module","main":"index.js"}');r.put('node_modules/testplug/index.js','export default true;');r.git('add .');r.git('commit -qm plugin');r.warm();r.start('cc');r.start('xx');r.ph='install';(r.m/'testplug').rename(r.h/'oldplug');t=now()
        run=sp.Popen(['pnpm','install','--no-frozen-lockfile','--fetch-retries=0'],env=dict(os.environ,HOME=str(r.h),TMPDIR=str(r.h)),cwd=r.r,stdout=sp.PIPE,stderr=sp.STDOUT,text=True)
        for i in range(23):
            sleep(max(0,t+i-now()));
            if i%4==1 and i<=17:r.write(b=True,suffix='//edit'+str(i))
            for s in ['cc','xx']:r.hook(s,'t')
            j=r.status();print('INSTALL',side,i,round(now()-t,2),run.poll(),j.get('revision'),str(j.get('failedRunners'))[:220])
        o=run.communicate(timeout=36)[0];print('PNPM',run.returncode,o[:1450]);r.write(suffix='//after');r.wait();r.cycle('cc','tt');r.cycle('xx','tt')
    finally:server.shutdown();r.close()
def old():
 r=R('v','s');dist=tmp.parent/'stable/plugins/claude-code/dist'
 def cli(name,*args):
    data=json.dumps(dict(session_id='cc',cwd=str(r.r),source='startup',hook_event_name='SessionStart' if name=='session-start' else 'PostToolBatch',tool_calls=[dict(tool_name='Read')])) if name!='cli/squeal' else ''
    p=sp.run(['node','--disable-warning=ExperimentalWarning',dist/(name+'.mjs'),*args],env=r.env,cwd=r.r,text=True,input=data,capture_output=True,timeout=30);print('STABLE',r.ph,name,args,p.returncode,(p.stdout+p.stderr)[:950].replace('\n','|'));return p
 try:
    cli('cli/squeal','--version');cli('cli/squeal','warmup');cli('cli/squeal','status','--wait','20000',r.path);cli('session-start');cli('post-tool-batch');
    for n in range(2):
        if n:
            r.ph='repair';r.repair();sleep(2);cli('cli/squeal','status','--wait','20000',r.path);sleep(1)
        r.ph='break'+str(n);r.lose('down-moon');sleep(2);cli('cli/squeal','status');
        for _ in range(4):cli('post-tool-batch')
 finally:cli('cli/squeal','stop')
for fn in ([install] if side=='base' else [install,old]):
 try:fn()
 except Exception:errors.append(fn.__name__);traceback.print_exc()
print('ERRORS',side,errors)
