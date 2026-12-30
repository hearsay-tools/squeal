import review1171 as p
import json,os,pty,select,shlex,signal,time,traceback
p.WRITER=p.WRITER.replace("process.on('SIGTERM',()=>fs.appendFileSync(root+'/term','x'));",'')
rows=[]
for label in ['head','base','stable']:
 for n in range(10):
  d,root,env=p.fixture('ci-command','ordinary');pid=None;fd=None
  x=dict(label=label,round=n)
  try:
   before=p.state(root)
   cmd=p.command(label,'ci-command',root,env)
   pid,fd=pty.fork()
   if pid==0:
    os.chdir(root);os.execvpe('/bin/bash',['bash','--noprofile','--norc','-i'],env)
   data=b''
   def drain(seconds):
    global data
    end=time.monotonic()+seconds
    while time.monotonic()<end:
     ready,_,_=select.select([fd],[],[],.02)
     if ready:
      try:data+=os.read(fd,65536)
      except OSError:return
   drain(.2)
   os.write(fd,(' '.join(map(shlex.quote,cmd))+'; echo CI_EXIT:$?\n').encode())
   deadline=time.monotonic()+15
   while not all(p.beats(d).values()) and time.monotonic()<deadline:drain(.02)
   x['ready']=all(p.beats(d).values());x['before']=p.owned(d)
   sent=time.monotonic();os.write(fd,b'\x03')
   deadline=time.monotonic()+5
   while b'CI_EXIT:' not in data.split(b'\r\n',1)[-1] and time.monotonic()<deadline:drain(.01)
   # Use the actual echoed marker line, not the command's echoed text.
   while not any(line.startswith(b'CI_EXIT:') or line.startswith(b'^CCI_EXIT:') for line in data.splitlines()) and time.monotonic()<deadline:drain(.01)
   x['exit_ms']=round((time.monotonic()-sent)*1000,2)
   at=p.beats(d);drain(.5);after=p.beats(d)
   x['writes_after_exit']={k:after[k]-at[k] for k in at};x['after']=p.owned(d);x['git_unchanged']=before==p.state(root)
   os.write(fd,b'echo SHELL_SURVIVED\nexit\n');drain(.2)
   x['transcript']=data.decode(errors='replace');x['shell_survived']='SHELL_SURVIVED' in x['transcript']
  except Exception as e:x['error']=repr(e);x['traceback']=traceback.format_exc()
  finally:
   if pid:
    try:os.kill(pid,signal.SIGKILL)
    except ProcessLookupError:pass
    try:os.waitpid(pid,0)
    except ChildProcessError:pass
   if fd is not None:os.close(fd)
   p.cleanup(d)
  rows.append(x);print(json.dumps(x),flush=True)
(p.OUT/'pty-grandchildren.json').write_text(json.dumps(rows,indent=2))
summary={label:{'cases':len(rr),'ready':sum(r.get('ready',False) for r in rr),'writing':sum(any(r.get('writes_after_exit',{}).values()) for r in rr),'survivors':sum(bool(r.get('after')) for r in rr),'git_changed':sum(r.get('git_unchanged') is False for r in rr),'errors':sum('error'in r for r in rr)} for label in p.BINS for rr in [[r for r in rows if r['label']==label]]}
(p.OUT/'pty-summary.json').write_text(json.dumps(summary,indent=2));print(json.dumps(summary))
