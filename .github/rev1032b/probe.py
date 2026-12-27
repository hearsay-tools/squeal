"""Independent release-binary SSH review. Every comparison uses a real runner exit."""
import os,sys,json,time,pathlib as P,subprocess as sp,tempfile,uuid,sqlite3,hashlib,threading,socket,socketserver,shutil,traceback
W=P.Path.cwd();OUT=W/'evidence/probe';OUT.mkdir(parents=True,exist_ok=True)
def emit(**x):print(json.dumps(x),flush=True)
def run(args,cwd=None,env=None,timeout=90,stdin=None):
    began=time.time_ns()//1000
    try:
        r=sp.run(list(map(str,args)),cwd=cwd,env=env,input=stdin,text=True,stdout=sp.PIPE,stderr=sp.PIPE,timeout=timeout)
        return dict(args=list(map(str,args)),code=r.returncode,out=r.stdout,err=r.stderr,begin_us=began,end_us=time.time_ns()//1000)
    except sp.TimeoutExpired:return dict(args=list(map(str,args)),code=124,out='',err='probe deadline',begin_us=began,end_us=time.time_ns()//1000)
def parsed(r):
    try:return json.loads(r['out'])
    except Exception:return {}
class TCP(socketserver.ThreadingTCPServer):allow_reuse_address=True;daemon_threads=True
class Delay(socketserver.BaseRequestHandler):
    def handle(self):
        other=socket.create_connection(('127.0.0.1',2222))
        def pump(a,b):
            try:
                while True:
                    x=a.recv(65536)
                    if not x:break
                    time.sleep(.05);b.sendall(x)
            except OSError:pass
            finally:
                try:b.shutdown(socket.SHUT_WR)
                except OSError:pass
        t=threading.Thread(target=pump,args=(self.request,other),daemon=True);t.start();pump(other,self.request);t.join(timeout=3);other.close()
class Lab:
    def __init__(self):
        self.dir=P.Path(os.environ['RUNNER_TEMP'])/'ssh1032b';self.dir.mkdir(exist_ok=True)
        self.server=sp.Popen(['sudo','/usr/sbin/sshd','-D','-e','-f',str(self.dir/'sshd_config')],stderr=open(self.dir/'sshd.log','w'))
        self.proxy=TCP(('127.0.0.1',2300),Delay);threading.Thread(target=self.proxy.serve_forever,daemon=True).start()
        for _ in range(50):
            try:socket.create_connection(('127.0.0.1',2222),.2).close();break
            except OSError:time.sleep(.1)
    def ssh(self,command,timeout=90):return run(['/usr/bin/ssh','-p','2222','-i',self.dir/'key','-o','StrictHostKeyChecking=no','-o','UserKnownHostsFile=/dev/null','-o','LogLevel=ERROR','reviewremote@127.0.0.1',command],timeout=timeout)
    def close(self):self.proxy.shutdown();self.proxy.server_close();self.server.terminate();self.server.wait(timeout=5)
class Fixture:
    def __init__(self,lab,tag,runner='vitest',count=6,remote=True):
        self.lab=lab;self.tag=tag;self.runner=runner;self.count=count;self.remote=remote
        self.dir=P.Path(tempfile.mkdtemp(prefix=f'r1032b-{tag}-'));self.root=self.dir/'project';self.root.mkdir();self.home=self.dir/'home';self.home.mkdir();self.out=OUT/f'{tag}-{runner}';self.out.mkdir(parents=True,exist_ok=True);self.wire=self.out/'wire';self.wire.mkdir();self.calls=[];self.session=str(uuid.uuid4());self.edited_at=time.time_ns()//1000
        self.env={**os.environ,'HOME':str(self.home),'XDG_CONFIG_HOME':str(self.home/'.config'),'XDG_STATE_HOME':str(self.home/'.state'),'XDG_CACHE_HOME':str(self.home/'.cache'),'XDG_DATA_HOME':str(self.home/'.local/share'),'TMPDIR':str(self.dir),'PATH':str(W/'.github/rev1032b/bin')+':'+os.environ['PATH'],'SQUEAL_RUNNER_HOST':str(W/'hosts'/tag/'cli/squeal.mjs'),'PROBE_WIRE':str(self.wire),'PYTHONDONTWRITEBYTECODE':'1','CI':'1','GIT_AUTHOR_NAME':'Review','GIT_AUTHOR_EMAIL':'review@example.invalid','GIT_COMMITTER_NAME':'Review','GIT_COMMITTER_EMAIL':'review@example.invalid'}
        for name in ['package.json','package-lock.json']:shutil.copy2(W/'tools'/name,self.root/name)
        (self.root/'node_modules').symlink_to(W/'tools/node_modules',target_is_directory=True)
        self.put('.gitignore','node_modules\n.probe/\n__pycache__/\n.pytest_cache/\n');self.put('identity.txt',str(uuid.uuid4()));self.put('source.mjs','export const value=1;\n')
        self.put('vitest.config.mjs',"export default {test:{include:['v/*.test.mjs'],maxWorkers:1,fileParallelism:false,watch:false}};\n")
        for n in range(count):self.put(f'v/t{n}.test.mjs',f"import {{test,expect}} from 'vitest';import {{value}} from '../source.mjs';test('value{n}',()=>expect(value).toBe(1));\n")
        config={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'complexity':{'enabled':False},'interrupt':{'onRegression':False},'runner':{'tierSize':4,'timeoutMs':30000}}
        self.put('squeal.config.json',json.dumps(config));self.git('init','-qb','main');self.git('add','-A');self.git('commit','-qm','fixture')
        tracked=run(['git','ls-files','node_modules'],self.root,self.env);assert tracked['code']==0 and not tracked['out'],tracked
        self.cache=f'/home/reviewremote/cache-{self.dir.name}'
        if remote:
            key='sshfixture';pool={'provider':'ssh','runners':'all','lanes':'all','planning':'remote','coverage':'off','environmentMode':'remote-key','whenLost':'not-run','maxLeases':1,'idleSleepMinutes':0,'providerConfig':{'target':'reviewremote@127.0.0.1','cache':self.cache,'node':shutil.which('node'),'args':['-p','2300','-i',str(lab.dir/'key'),'-o','StrictHostKeyChecking=no','-o','UserKnownHostsFile=/dev/null','-o','IdentitiesOnly=yes','-o','LogLevel=ERROR']}}
            path=self.home/'.config/squeal/pools.json';path.parent.mkdir(parents=True);path.write_text(json.dumps({'pools':{key:pool},'repositories':{str(self.root):{'stack':[key],'start':'eager','whenFull':'not-run'}}}))
    def put(self,path,text):p=self.root/path;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(text)
    def git(self,*args):
        r=run(['git',*args],self.root,self.env);assert r['code']==0,r
    def cli(self,*args,stdin=None,timeout=90):
        r=run([W/'bins'/self.tag,*args],self.root,self.env,timeout,stdin);self.calls.append(r);return r
    def hook(self,event='post-tool-use'):
        payload={'cwd':str(self.root),'session_id':self.session,'hook_event_name':{'session-start':'SessionStart','post-tool-use':'PostToolUse','stop':'Stop','session-end':'SessionEnd'}[event],'tool_name':'Edit','tool_input':{'file_path':str(self.root/'source.mjs')},'tool_response':{'ok':True}}
        if self.tag=='stable':
            name='post-tool-batch' if event=='post-tool-use' else event
            if event=='post-tool-use':payload.update(hook_event_name='PostToolBatch',tool_names=['Edit'])
            r=run(['node',W/'hosts/stable'/f'{name}.mjs'],self.root,self.env,15,json.dumps(payload));self.calls.append(r)
        else:r=self.cli('hook','codex',event,stdin=json.dumps(payload),timeout=15)
        assert r['code']==0,r
        return r
    def snapshot(self,wait=False):
        args=['status','.','--json']+(['--wait','10000'] if wait else [])
        r=self.cli(*args,timeout=15);status=parsed(r);self.worktree_id=status.get('worktreeId');return status,{f['path']:f for f in status.get('selection',{}).get('testFiles',[])},r
    def settle(self,expected,limit=180):
        end=time.monotonic()+limit;last={};files={}
        while time.monotonic()<end:
            last,files,raw=self.snapshot(wait=True)
            if last.get('selection',{}).get('complete') and len(files)==self.count and all(f.get('state')=='current' and f.get('verdict')==expected for f in files.values()):return last,files
            time.sleep(.2)
        raise RuntimeError(json.dumps(dict(reason='missing current counts',expected=self.count,files=files,last=last))[:5000])
    def common_dir(self):
        answer=run(['git','rev-parse','--git-common-dir'],self.root,self.env);assert answer['code']==0,answer
        return (self.root/answer['out'].strip()).resolve()
    def db_rows(self):
        db=self.common_dir()/'squeal/store.sqlite';c=sqlite3.connect(f'file:{db}?mode=ro',uri=True);c.row_factory=sqlite3.Row
        try:
            sql="SELECT c.project,c.test_path,k.outcome,k.validity,t.key,t.revision,r.outcome result_outcome,r.run_id,r.recorded_at FROM checks c JOIN known_states k ON c.id=k.check_id JOIN test_file_keys t ON t.worktree_id=k.worktree_id AND t.project=c.project AND t.path=c.test_path LEFT JOIN results r ON r.check_id=c.id AND r.key=t.key WHERE c.kind='test' AND k.worktree_id=?"
            return {r['test_path']:dict(r) for r in c.execute(sql,(self.worktree_id,))}
        finally:c.close()
    def remote_root(self):
        command=f"find {self.cache} -name identity.txt -not -path '*/node_modules/*' -print"
        r=self.lab.ssh(command);assert r['code']==0,r
        want=(self.root/'identity.txt').read_text();found=[]
        for p in r['out'].splitlines():
            got=self.lab.ssh('cat '+p)
            if got['code']==0 and got['out']==want:found.append(str(P.PurePosixPath(p).parent))
        assert len(found)==1,found
        import shlex
        code="import os,json,pathlib;root=pathlib.Path('.').resolve();m=root/'node_modules';print(json.dumps(dict(uid=os.getuid(),root=str(root),modules=str(m.resolve()),link=m.is_symlink())));assert m.is_dir() and not m.is_symlink() and m.resolve().is_relative_to(root)"
        owned=self.lab.ssh('cd '+shlex.quote(found[0])+' && python3 -c '+shlex.quote(code));assert owned['code']==0,owned
        emit(type='remote-install',tag=self.tag,fixture=self.runner,actual=parsed(owned))
        return found[0]
    def compare(self,phase,status,files,hooks):
        db=self.db_rows();assert len(db)==self.count,db
        root=self.remote_root() if self.remote else str(self.root);messages=[h for h in hooks if h['out']]
        for path,file in sorted(files.items()):
            local={n:hashlib.sha256((self.root/n).read_bytes()).hexdigest() for n in [path,'source.mjs','vitest.config.mjs','package.json','package-lock.json']}
            code="import hashlib,json,pathlib;root=pathlib.Path('.');print(json.dumps({p:hashlib.sha256((root/p).read_bytes()).hexdigest() for p in "+repr(list(local))+"}))"
            import shlex
            hashes=self.lab.ssh('cd '+shlex.quote(root)+' && python3 -c '+shlex.quote(code)) if self.remote else run(['python3','-c',code],root,self.env)
            assert hashes['code']==0 and json.loads(hashes['out'])==local,(local,hashes)
            args=['node','node_modules/vitest/vitest.mjs','run','--config','vitest.config.mjs',path]
            plain=self.lab.ssh('cd '+shlex.quote(root)+' && '+shlex.join(args),timeout=60) if self.remote else run(args,root,self.env,timeout=60)
            assert plain['code'] in [0,1] and re_has_test(plain),(path,plain)
            wanted='pass' if plain['code']==0 else 'fail';row=db[path];match=file['verdict']==row['outcome']==row['result_outcome']==wanted and file['state']=='current' and row['validity']=='current' and bool(row['key'])
            emit(type='comparison',tag=self.tag,runner=self.runner,phase=phase,path=path,remote=self.remote,remote_root=root,edit_at_us=self.edited_at,message_at_us=[h['end_us'] for h in messages],stored_verdict=row['outcome'],stored_key=row['key'],stored_revision=row['revision'],stored_result=row,status_file=file,plain_exit=plain['code'],plain=plain,byte_hashes=local,remote_hashes=parsed(hashes),match=match)
            assert match,(file,row,plain)
    def save(self):
        common=self.common_dir();(self.out/'calls.json').write_text(json.dumps(self.calls));logs={str(p.relative_to(common)):p.read_text(errors='replace') for p in (common/'squeal').rglob('*.log')};(self.out/'logs.json').write_text(json.dumps(logs))
        p=common/'squeal/store.sqlite'
        if p.exists():
            c=sqlite3.connect(f'file:{p}?mode=ro',uri=True);dest=sqlite3.connect(self.out/'store.sqlite');c.backup(dest);dest.close();c.close()
def re_has_test(result):
    import re
    text=re.sub(r'\x1b\[[0-9;]*m','',result['out']+result['err'])
    return bool(re.search(r'Test Files\s+1\s+(passed|failed)',text))
def pilot(lab,tag):
    f=Fixture(lab,tag);executed=0
    try:
        start=f.cli('start');assert start['code']==0,start
        hooks=[f.hook('session-start')];status,files=f.settle('pass');hooks.append(f.hook());f.compare('baseline',status,files,hooks);executed+=1
        for step in range(2):
            good=bool(step);f.edited_at=time.time_ns()//1000;f.put('source.mjs',f'export const value={int(good)}; // step{step}\n');hooks=[f.hook()];status,files=f.settle('pass' if good else 'fail')
            for _ in range(4):hooks.append(f.hook());time.sleep(.3)
            f.compare(f'edit{step}',status,files,hooks);executed+=1
        emit(type='executed',tag=tag,cells=executed,expected_cells=3,file_comparisons=executed*f.count,expected_file_comparisons=18);assert executed==3
    finally:
        f.save();f.hook('session-end');f.cli('stop','--until-start',timeout=60)
if __name__=='__main__':
    lab=Lab()
    try:
        for tag in ['base','merge']:pilot(lab,tag)
    except Exception as e:emit(type='probe_error',error=repr(e),trace=traceback.format_exc());raise
    finally:lab.close()
