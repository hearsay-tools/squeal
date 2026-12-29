import pathlib,socket,struct,json,threading,time

def recv(s,n):
 out=b''
 while len(out)<n:
  b=s.recv(n-len(out))
  if not b:raise EOFError()
  out+=b
 return out

def frame(s):
 h=recv(s,4);return h+recv(s,struct.unpack('>I',h)[0])

class Relay:
 def __init__(self,r,mode,after_page=False):
  self.mode=mode;self.after_page=after_page;self.paged=False;self.paused=threading.Event();self.resume=threading.Event();self.ending=threading.Event();self.timeline=[]
  self.real=next((r.home if mode=='stable' else r.home/'squeal').glob('squeal-????????????????.sock' if mode=='stable' else '*.sock'))
  self.env=r.env.copy()
  if mode=='stable':
   self.actual=self.real.with_name(self.real.name+'.up');self.real.rename(self.actual);self.proxy=self.real
  else:
   self.actual=self.real;runtime=r.home/'proxy';runtime.mkdir(mode=0o700,exist_ok=True);(runtime/'squeal').mkdir(mode=0o700,exist_ok=True)
   self.proxy=runtime/'squeal'/self.real.name;self.env['XDG_RUNTIME_DIR']=str(runtime)
  self.listener=socket.socket(socket.AF_UNIX);self.listener.bind(str(self.proxy));self.proxy.chmod(0o600);self.listener.listen();self.listener.settimeout(.1)
  self.thread=threading.Thread(target=self.accept,daemon=True);self.thread.start()
 def pause(self,kind):
  if self.paused.is_set():return
  self.timeline.append(kind);self.paused.set()
  if not self.resume.wait(30):raise RuntimeError('relay gate expired')
 def serve(self,c):
  try:
   with c,socket.socket(socket.AF_UNIX) as upstream:
    upstream.connect(str(self.actual))
    if self.mode=='stable':
     def line(s):
      buf=b''
      while not buf.endswith(b'\n'):buf+=recv(s,1)
      return buf
     data=line(c);upstream.sendall(data);reply=line(upstream);req=json.loads(data);answer=json.loads(reply)
     if req.get('type') in ['sync','sync-status'] and answer.get('revision') is not None:self.pause('sync-reply')
     c.sendall(reply)
    else:
     c.sendall(frame(upstream));data=frame(c);tag=data[4];payload=json.loads(data[5:]);params=payload[-1]
     ispage=tag==15 and params[-1][0]=='page'
     if ispage and not self.after_page:self.pause('before-page')
     if tag==14 and self.after_page and self.paged:self.pause('proof-after-page')
     upstream.sendall(data);reply=frame(upstream)
     if self.mode=='base' and tag==4:self.pause('refresh-reply')
     if ispage:self.paged=True
     c.sendall(reply)
  except (EOFError,BrokenPipeError,ConnectionResetError):pass
  except Exception as e:self.timeline.append('error:'+str(e))
 def accept(self):
  while not self.ending.is_set():
   try:c,_=self.listener.accept();threading.Thread(target=self.serve,args=(c,),daemon=True).start()
   except socket.timeout:pass
 def close(self):
  self.resume.set();self.ending.set();self.thread.join();self.listener.close();self.proxy.unlink(missing_ok=True)
  if self.mode=='stable':self.actual.rename(self.real)
