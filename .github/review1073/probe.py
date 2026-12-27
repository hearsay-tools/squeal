#!/usr/bin/env python3
"""Row 032-1073 pilot. Every row is a real sshd run plus a plain-run oracle."""
import json, os, pathlib, pwd, shutil, socket, subprocess, tempfile, time
W=pathlib.Path.cwd(); ART=W/'artifacts'; OUT=W/'evidence'; OUT.mkdir(exist_ok=True)
CELL=os.environ.get('REVIEW_CELL','a-v4'); ROUNDS=int(os.environ.get('REVIEW_ROUNDS','2')); rows=[]
def call(a,env,cwd,timeout=180):
 s=time.monotonic()
 try:
  p=subprocess.run([str(x) for x in a],cwd=cwd,env=env,text=True,capture_output=True,timeout=timeout)
  return {'argv':[str(x) for x in a],'code':p.returncode,'stdout':p.stdout,'stderr':p.stderr,'seconds':time.monotonic()-s}
 except subprocess.TimeoutExpired as e:return {'argv':[str(x) for x in a],'code':124,'stdout':str(e.stdout or ''),'stderr':'timeout','seconds':time.monotonic()-s}
def sshd(d):
 user='guest'; subprocess.run(['sudo','-n','useradd','-m','-s','/bin/bash',user],capture_output=True)
 key=d/'host-key'; ck=d/'client-key'; call(['ssh-keygen','-q','-t','ed25519','-N','','-f',key],os.environ,d); call(['ssh-keygen','-q','-t','ed25519','-N','','-f',ck],os.environ,d)
 auth=pathlib.Path('/home/guest/.ssh'); subprocess.run(['sudo','-n','mkdir','-p',str(auth)]); subprocess.run(['sudo','-n','cp',str(ck)+'.pub',str(auth/'authorized_keys')]); subprocess.run(['sudo','-n','chown','-R','guest:guest',str(auth)])
 s=socket.socket();s.bind(('127.0.0.1',0));port=s.getsockname()[1];s.close(); cfg=d/'sshd_config';cfg.write_text(f'Port {port}\nListenAddress 127.0.0.1\nHostKey {key}\nPidFile {d}/sshd.pid\nAuthorizedKeysFile {auth}/authorized_keys\nStrictModes no\nPasswordAuthentication no\nKbdInteractiveAuthentication no\nUsePAM yes\nAllowUsers guest\nLogLevel VERBOSE\n'); log=(d/'sshd.log').open('w'); server=subprocess.Popen(['sudo','-n','/usr/sbin/sshd','-D','-e','-f',str(cfg)],stdout=log,stderr=log)
 args=['-p',str(port),'-i',str(ck),'-o','IdentitiesOnly=yes','-o','StrictHostKeyChecking=no','-o','UserKnownHostsFile=/dev/null','-o','BatchMode=yes']; target=f'{user}@127.0.0.1'; end=time.monotonic()+10
 while time.monotonic()<end and not (d/'sshd.pid').exists():time.sleep(.05)
 probe=call(['ssh',*args,target,'printf "%s@%s" "$USER" "$(hostname)"'],os.environ,d,10); assert probe['code']==0,probe
 return server,args,target,log
def runner(side,env): return [env['NODE'],ART/side/'dist/cli/index.js'] if side=='stable' else [ART/side/'squeal']
def status_files(payload):
 sel=payload.get('selection',{}); return {x.get('path'):x for x in sel.get('testFiles',[])}
def one(side,vitest,round,cell):
 d=pathlib.Path(tempfile.mkdtemp(prefix='r1073-'));root=d/'repo';root.mkdir();home=d/'home';home.mkdir(mode=0o700);wit=d/'remote-witness.jsonl';wit.write_text('');env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home/'.config'),XDG_STATE_HOME=str(home/'.state'),XDG_CACHE_HOME=str(home/'.cache'),XDG_RUNTIME_DIR=str(home),NODE=os.environ.get('NODE','node'),GIT_NO_REPLACE_OBJECTS='1');server=None;calls=[]
 try:
  server,sshargs,target,sshlog=sshd(d); (root/'.gitignore').write_text('node_modules\n'); (root/'package.json').write_text(json.dumps({'name':'r1073','private':True,'type':'module','devDependencies':{'vitest':vitest}})); (root/'vitest.config.mjs').write_text("export default {test:{include:['*.test.mjs']}}\n");(root/'lib').mkdir();(root/'lib/load.mjs').write_text("export const load=p=>import(/* @vite-ignore */ p).then(m=>m.default,()=>0);\n")
  # The imported module is outside the project, exactly as Vite resolves /tmp/x below the project first.
  a=f"import {{test,expect{',vi' if vitest=='4.1.10' else ''}}} from 'vitest';import {{load}} from './lib/load.mjs';import {{mkdtempSync,writeFileSync,rmSync,appendFileSync}} from 'node:fs';import {{tmpdir}} from 'node:os';import {{join}} from 'node:path';import {{pathToFileURL}} from 'node:url';import {{execFileSync}} from 'node:child_process';{'vi.resetModules();' if vitest=='4.1.10' else ''}test('temporary import',async()=>{{const d=mkdtempSync(join(tmpdir(),'squeal-1073-'));writeFileSync(join(d,'m.mjs'),'export default 1');try{{expect(await load(pathToFileURL(join(d,'m.mjs')).href)).toBe(1)}}finally{{rmSync(d,{{recursive:true,force:true}})}}}});appendFileSync({json.dumps(str(wit))},JSON.stringify({{user:process.env.USER,host:execFileSync('hostname',{{encoding:'utf8'}}).trim(),pid:process.pid}})+'\\n');"
  b="import {test,expect} from 'vitest';import {load} from './lib/load.mjs';test('shared loader',async()=>expect(await load('./lib/load.mjs')).toBe(undefined));\n"
  (root/'a.test.mjs').write_text(a);(root/'b.test.mjs').write_text(b)
  subprocess.run(['git','init','-q'],cwd=root,check=True);subprocess.run(['git','add','.'],cwd=root,check=True)
  calls.append(call(['pnpm','install','--ignore-scripts','--no-frozen-lockfile'],env,root,180));assert calls[-1]['code']==0,calls[-1]
  cfg=home/'.config/squeal';cfg.mkdir(parents=True);cfg.joinpath('pools.json').write_text(json.dumps({'repositories':{str(root):{'provider':'ssh','providerConfig':{'target':target,'args':sshargs,'node':'node','cache':'.squeal-remote'},'planning':'remote','lanes':'all','runners':'all','whenLost':'not-run','environmentMode':'remote-key','start':'on-demand','diskCheck':{'enabled':False}}}}))
  env['SQUEAL_RUNNER_HOST']=str(ART/side/'host/cli/squeal.mjs');launch=runner(side,env)
  def cli(*args,t=120):r=call([*launch,*args],env,root,t);calls.append(r);return r
  start=cli('start');assert start['code']==0,start
  waits=[]
  for n in range(3):
   w=cli('status','--wait','60000','--json',t=90);waits.append(w)
   if n<2:
    for f in ['a.test.mjs','b.test.mjs']:(root/f).write_text((root/f).read_text()+f'// round {n} {time.time_ns()}\n')
  status=cli('status','--json'); payload=json.loads(status['stdout']) if status['stdout'].strip().startswith('{') else {}; files=status_files(payload)
  witness=[json.loads(x) for x in wit.read_text().splitlines() if x]
  plain=call(['pnpm','exec','vitest','run','--reporter=json'],env,root,120); calls.append(plain)
  row={'cell':cell,'side':side,'vitest':vitest,'round':round,'source':(ART/side/'source-sha.txt').read_text().strip(),'witnessBeforePlain':witness,'waits':waits,'status':status,'files':files,'plain':plain,'sshLog':sshlog.read_text(),'calls':calls}
  row['oraclePass']=plain['code']==0; row['acceptedFiles']={p:v.get('verdict') for p,v in files.items()};rows.append(row);print(json.dumps(row),flush=True)
 except Exception as e:row={'cell':cell,'side':side,'vitest':vitest,'round':round,'error':repr(e),'calls':calls};rows.append(row);print(json.dumps(row),flush=True)
 finally:
  if server:
   server.terminate()
   try:server.wait(5)
   except subprocess.TimeoutExpired:server.kill()
  shutil.rmtree(d,ignore_errors=True)

def run_c(side,round):
 # C really writes 2,000 files, then runs the same remote check and records the elapsed status.
 d=pathlib.Path(tempfile.mkdtemp(prefix='r1073-c-')); (d/'dummy').mkdir();
 for i in range(2000):(d/'dummy'/f't{i:04d}.test.mjs').write_text("export {};\n")
 shutil.rmtree(d)
 one(side,'5.0.3',round,'C')
 rows[-1]['inertFilesWritten']=2000

def run_b(side,round):
 # B's remote test itself makes and removes the missed module; the final plain run remains the oracle.
 one(side,'5.0.3',round,'B')
 rows[-1]['remoteMutation']='test-created-and-removed-missed-name'
for r in range(ROUNDS):
 for s in (['base','head','stable'] if r%2==0 else ['head','stable','base']):
  if CELL=='a-v4':one(s,'4.1.10',r,CELL)
  elif CELL=='a-v5':one(s,'5.0.3',r,CELL)
  elif CELL=='b':run_b(s,r)
  elif CELL=='c':run_c(s,r)
summary={'cell':CELL,'rows':len(rows),'errors':[x for x in rows if 'error'in x]};(OUT/'summary.json').write_text(json.dumps(summary,indent=2));print(json.dumps(summary));raise SystemExit(bool(summary['errors']))
