"""Three paired observations, ten linked roots and 3,000 moved files each."""
import os,pathlib,tempfile,subprocess,json,time,socket,struct,hashlib,resource
base=pathlib.Path(os.environ['GITHUB_WORKSPACE'])
host=str(base/'plugins/claude-code/dist/cli/squeal.mjs')
def run(args,cwd,env,timeout=30):
 return subprocess.run(args,cwd=cwd,env=env,capture_output=True,text=True,timeout=timeout)
def receive(s,n):
 out=b''
 while len(out)<n:
  b=s.recv(n-len(out))
  if not b:raise EOFError()
  out+=b
 return out
def read(s):return json.loads(receive(s,struct.unpack('>I',receive(s,4))[0]))
def call(path,tag,params):
 with socket.socket(socket.AF_UNIX) as s:
  s.settimeout(10);s.connect(str(path));hello=read(s)
  packet=bytes([tag])+json.dumps([1,*hello[1:4],int(time.time()*1000)+8000,params],separators=(',',':'),ensure_ascii=False).encode()
  s.sendall(struct.pack('>I',len(packet))+packet);reply=read(s)
  if not reply[2]:raise RuntimeError(f'refused: {reply[3]}')
  return reply[3]
def proc(pid):
 fields=pathlib.Path(f'/proc/{pid}/stat').read_text().split(') ')[1].split()
 return dict(cpuTicks=int(fields[11])+int(fields[12]),rssKiB=int(fields[21])*os.sysconf('SC_PAGE_SIZE')//1024)
for pair in range(3):
 for mode in (['base','candidate'] if pair%2==0 else ['candidate','base']):
  exe=str(base/('review-bin/squeal' if mode=='candidate' else 'base-bin/squeal'))
  with tempfile.TemporaryDirectory(prefix='edit-cost-') as name:
   home=pathlib.Path(name);root=home/'repo';root.mkdir()
   env={'HOME':name,'PATH':os.environ['PATH'],'TMPDIR':name,'XDG_RUNTIME_DIR':name,'SQUEAL_RUNNER_HOST':host}
   def cli(root,*args):return run([exe,*args],root,env)
   def git(*args):
    p=run(['git',*args],root,env)
    if p.returncode:raise RuntimeError(p.stderr)
   git('init','-q')
   (root/'node_modules').mkdir();(root/'package.json').write_text('{"type":"module"}')
   (root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}],'checks':[{'name':'manual','runner':'nodeTest','at':'manual'}],'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'complexity':{'enabled':False}}))
   for i in range(300):(root/f't{i}.test.mjs').write_text(f"import test from 'node:test';test('t{i}',()=>{{}});\n")
   git('add','.');git('-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture')
   roots=[root]
   for i in range(9):
    path=home/f'w{i}';git('worktree','add','--detach','-q',str(path));(path/'node_modules').mkdir();roots.append(path)
   for path in roots:
    p=cli(path,'start')
    if p.returncode:raise RuntimeError(p.stderr)
    until=time.monotonic()+15
    while True:
     p=cli(path,'status','--json');v=json.loads(p.stdout)
     if v.get('testFilesListed') and not v.get('runnerPartPending'):break
     if time.monotonic()>until:raise RuntimeError(f'not listed {v}')
     time.sleep(.05)
    payload=json.dumps(dict(session_id='cost',cwd=str(path),hook_event_name='SessionStart',source='startup'))
    subprocess.run([exe,'hook','claude-code','session-start'],cwd=path,env=env,input=payload,text=True,capture_output=True,timeout=20)
   sock=next((home/'squeal').glob('*.sock'))
   with socket.socket(socket.AF_UNIX) as s:
    s.connect(str(sock));pid=struct.unpack('3i',s.getsockopt(socket.SOL_SOCKET,socket.SO_PEERCRED,12))[0]
   before=proc(pid);child0=resource.getrusage(resource.RUSAGE_CHILDREN);t=time.monotonic()
   hook_ms=[]
   for wave in range(2):
    for path in roots:
     for i in range(300):(path/f't{i}.test.mjs').write_text(f"import test from 'node:test';test('t{i}',()=>{{}});//{wave}\n")
     payload=json.dumps(dict(session_id='cost',cwd=str(path),hook_event_name='PostToolUse',tool_name='Bash',tool_input={'command':'true'},tool_response=''))
     for _ in range(3):
      t0=time.monotonic();p=subprocess.run([exe,'hook','claude-code','post-tool-use'],cwd=path,env=env,input=payload,text=True,capture_output=True,timeout=20);hook_ms.append(round(1000*(time.monotonic()-t0),2))
      if p.returncode:raise RuntimeError(f'hook {p.returncode} {p.stderr}')
   wall=round(1000*(time.monotonic()-t));after=proc(pid);child1=resource.getrusage(resource.RUSAGE_CHILDREN)
   print(json.dumps(dict(kind='cost',pair=pair,mode=mode,roots=10,files=3000,editWaves=2,toolCalls=60,wallMs=wall,hookMs=hook_ms,daemonBefore=before,daemonAfter=after,clientCpuS=round(child1.ru_utime+child1.ru_stime-child0.ru_utime-child0.ru_stime,4))),flush=True)
   # Inspection comes after the timed no-wait edit/tool-call section.
   stats=call(sock,7,None);pages=[]
   for path in roots:
    worktree=hashlib.sha256(str(path.resolve()).encode()).hexdigest()[:16]
    rec=next(r for r in stats['roots'] if r['worktree']==worktree)
    reg=rec['registration']
    obs=call(sock,4,[str(path),reg,False])['observation']
    page=call(sock,15,[str(path),reg,['page',obs['revision'],0]])
    pages.append(dict(files=len(page['files']),moved=sum('edit' in f for f in page['files'])))
   print(json.dumps(dict(kind='bounded',pair=pair,mode=mode,pages=pages,rssKiB=proc(pid)['rssKiB'])),flush=True)
   for path in roots:cli(path,'stop')
