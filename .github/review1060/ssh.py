"""Shipping CLI control over an isolated, genuine localhost OpenSSH transport."""
import collections,json,os,pathlib,pwd,shutil,signal,socket,sqlite3,subprocess,tempfile,time,traceback
W=pathlib.Path.cwd();OUT=W/'evidence'/'ssh';OUT.mkdir(parents=True,exist_ok=True)
ROWS=[]
def call(args,env=None,cwd=None,timeout=90):
    start=time.monotonic()
    try:
        p=subprocess.run(list(map(str,args)),env=env,cwd=cwd,capture_output=True,text=True,timeout=timeout)
        return dict(args=list(map(str,args)),code=p.returncode,out=p.stdout,err=p.stderr,seconds=time.monotonic()-start)
    except subprocess.TimeoutExpired:return dict(args=list(map(str,args)),code=124,out='',err='probe deadline',seconds=time.monotonic()-start)
def save(row):
    ROWS.append(row);(OUT/f'{len(ROWS):03d}.json').write_text(json.dumps(row,indent=2));print(json.dumps(row),flush=True)
def ps():
    return [tuple(map(int,l.split())) for l in subprocess.check_output(['ps','-eo','pid=,ppid='],text=True).splitlines()]
def children(pid):return [p for p,parent in ps() if parent==pid]
def descendants(pid):
    found=[];todo=[pid]
    while todo:
        more=children(todo.pop());found+=more;todo+=more
    return found

def run(side,round):
    d=pathlib.Path(tempfile.mkdtemp(prefix='r1060-ssh-'));home=d/'home';home.mkdir(mode=0o700);root=d/'repo';root.mkdir();remote=d/'remote';remote.mkdir()
    env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home/'.config'),XDG_STATE_HOME=str(home/'.state'),XDG_CACHE_HOME=str(home/'.cache'),XDG_RUNTIME_DIR=str(home),SQUEAL_RUNNER_HOST=str(W/'releases'/side/'host/cli/squeal.mjs'),GIT_NO_REPLACE_OBJECTS='1')
    for key in ['GH_TOKEN','GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN']:env.pop(key,None)
    binary=W/'releases'/side/'squeal';calls=[]
    def cli(*args,timeout=90):
        r=call([binary,*args],env,root,timeout);calls.append(r);return r
    server=None;listener=None
    try:
        for name in ['host','client']:assert call(['ssh-keygen','-q','-t','ed25519','-N','','-f',d/name])['code']==0
        sock=socket.socket();sock.bind(('127.0.0.1',0));port=sock.getsockname()[1];sock.close()
        user=pwd.getpwuid(os.getuid()).pw_name
        config=d/'sshd_config';config.write_text(f'Port {port}\nListenAddress 127.0.0.1\nHostKey {d}/host\nPidFile {d}/sshd.pid\nAuthorizedKeysFile {d}/client.pub\nStrictModes no\nPasswordAuthentication no\nKbdInteractiveAuthentication no\nUsePAM yes\nPermitRootLogin no\nAllowUsers {user}\nLogLevel VERBOSE\n')
        serverlog=(d/'sshd.log').open('w');server=subprocess.Popen(['sudo','-n','/usr/sbin/sshd','-D','-e','-f',str(config)],stdout=serverlog,stderr=serverlog)
        args=['-p',str(port),'-i',str(d/'client'),'-o','IdentitiesOnly=yes','-o','StrictHostKeyChecking=no','-o','UserKnownHostsFile=/dev/null','-o','BatchMode=yes']
        target=user+'@127.0.0.1'
        by=time.monotonic()+10
        while time.monotonic()<by:
            if (d/'sshd.pid').exists():listener=int((d/'sshd.pid').read_text());break
            time.sleep(.05)
        assert listener,'sshd not listening'
        connected=call(['ssh',*args,target,'printf connected'],timeout=10);calls.append(connected);assert connected['code']==0,connected
        cfg=home/'.config/squeal';cfg.mkdir(parents=True)
        entry=dict(provider='ssh',providerConfig=dict(target=target,args=args,node=shutil.which('node'),cache=str(remote)),runners='all',planning='remote',whenLost='not-run',environmentMode='remote-key',start='on-demand')
        (cfg/'pools.json').write_text(json.dumps(dict(repositories={str(root):entry})))
        (root/'.gitignore').write_text('node_modules\n');(root/'package.json').write_text('{"type":"module"}\n')
        (root/'squeal.config.json').write_text(json.dumps(dict(nodeTest=[dict(name='app',include=['*.test.mjs'])],vitest=dict(exclude=['**/*']),baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),lint=dict(enabled=False),complexity=dict(enabled=False),interrupt=dict(onRegression=False),runner=dict(timeoutMs=30000,tierSize=2))))
        log=d/'executed.jsonl';log.write_text('')
        for i in range(20):
            (root/f't{i:02d}.test.mjs').write_text("import test from'node:test';import fs from'node:fs';const f="+json.dumps(str(log))+";const id="+json.dumps(f't{i:02d}.test.mjs')+";function say(phase){fs.appendFileSync(f,JSON.stringify({id,phase,pid:process.pid,at:Date.now()})+'\\n')}test('slow',async()=>{say('open');await new Promise(r=>setTimeout(r,1500));say('end')});\n")
        assert call(['git','init','-q'],env,root)['code']==0
        assert call(['git','add','.'],env,root)['code']==0
        started=time.monotonic();start=cli('start');assert start['code']==0,start
        by=time.monotonic()+30
        while time.monotonic()<by and len(log.read_text().splitlines())<2:time.sleep(.02)
        before=[json.loads(l) for l in log.read_text().splitlines()];assert any(l['phase']=='open' for l in before),calls
        process_table=subprocess.check_output(['ps','-eo','pid=,ppid=,comm=,args='],text=True)
        owned=set(descendants(listener));transport=[]
        for line in process_table.splitlines():
            fields=line.split(None,3)
            if len(fields)>=3 and int(fields[0])in owned and fields[2].startswith('sshd'):transport.append(int(fields[0]))
        killed=transport;assert killed,'no active server-side SSH transport'
        killed_at=time.monotonic();kill=call(['sudo','-n','kill','-KILL',*map(str,killed)]);calls.append(kill);assert kill['code']==0,kill
        dbpath=root/'.git/squeal/store.sqlite';accepted=collections.defaultdict(set);snapshots=[];all_passed=False
        by=time.monotonic()+80;next_status=0
        while time.monotonic()<by:
            try:
                with sqlite3.connect('file:'+str(dbpath)+'?mode=ro',uri=True,timeout=.1) as db:
                    results=db.execute('SELECT c.test_path,c.kind,c.full_name,r.key,r.run_id,r.outcome FROM results r JOIN checks c ON c.id=r.check_id').fetchall()
                    for p,kind,name,key,rid,outcome in results:
                        if outcome=='pass':accepted[(p,kind,name,key)].add(rid)
                    valid=db.execute("SELECT DISTINCT c.test_path FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.outcome='pass' AND s.validity='current'").fetchall()
                    if len(valid)==20:all_passed=True;break
            except sqlite3.Error:pass
            if time.monotonic()>=next_status:
                snapshots.append(dict(at=time.monotonic()-killed_at,read=cli('status','--json',timeout=5)));next_status=time.monotonic()+.5
            time.sleep(.02)
        seconds=time.monotonic()-killed_at
        status=cli('status','--json');wait=cli('status','--wait','5000','.',timeout=10)
        executed=[json.loads(l) for l in log.read_text().splitlines()];ended=collections.Counter(l['id'] for l in executed if l['phase']=='end')
        double=[dict(check=list(k),runs=sorted(v)) for k,v in accepted.items() if len(v)>1]
        save(dict(case='shipping-ssh',side=side,round=round,source=(W/'releases'/side/'source-sha.txt').read_text().strip(),all_passed=all_passed,seconds_to_all_passed=seconds,files_without_result=20-len(set(k[0] for k in accepted)),duplicate_stored_results=double,execution_ends=dict(ended),executions=executed,transport_process_table=process_table,before=before,killed=killed,killed_seconds_after_start=killed_at-started,status=status,wait=wait,calls=calls,snapshots=snapshots,sshd_log=(d/'sshd.log').read_text()))
    except Exception:
        save(dict(case='shipping-ssh',side=side,round=round,error=traceback.format_exc(),calls=calls,sshd_log=(d/'sshd.log').read_text() if (d/'sshd.log').exists() else ''))
    finally:
        cli('stop',timeout=10)
        if listener:
            pids=descendants(listener)+[listener]
            call(['sudo','-n','kill','-TERM',*map(str,pids)])
        if server:
            try:server.wait(timeout=5)
            except subprocess.TimeoutExpired:server.terminate()
        shutil.rmtree(d,ignore_errors=True)

for i in range(int(os.environ.get('REVIEW_ROUNDS','2'))):
    for side in ['base','head'] if i%2==0 else ['head','base']:run(side,i)
summary=dict(rows=len(ROWS),errors=sum('error'in r for r in ROWS),head_wrong=sum(r.get('side')=='head' and (not r.get('all_passed',False) or bool(r.get('duplicate_stored_results'))) for r in ROWS))
(OUT/'summary.json').write_text(json.dumps(summary,indent=2));print(json.dumps(summary));raise SystemExit(bool(summary['errors'] or summary['head_wrong']))
