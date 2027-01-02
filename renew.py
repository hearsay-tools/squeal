from scene import *
def seen(a,s):
 with sqlite3.connect(a.db) as c:return c.execute('SELECT last_seen_at FROM consumers WHERE session_id=?',(s,)).fetchone()[0]
class Once(Relay):
 def __init__(self,a,began):
  self.began=began;self.refused=False;self.frames=[];super().__init__(a,'once')
 def ms(self):return round((now()-self.began)*1000)
 def forward(self,c):
  try:
   with c,socket.socket(socket.AF_UNIX) as u:
    u.connect(str(self.real));c.sendall(frame(u));req=frame(c);body=req[5:];poll=b'"poll"' in body
    self.frames.append((self.ms(),req[4],poll))
    if poll:
     self.polls.append(self.ms())
     if self.ms()>5700 and not self.refused:
      self.refused=True;return
    u.sendall(req);c.sendall(frame(u))
    if poll:
     if not self.refused:self.done.wait(max(0,6.0-(now()-self.began)))
     else:u.recv(1)
  except (OSError, EOFError):pass

def run(v):
 a=Scene(v,1);r=a.roots[0];s='renew';a.open(r,s);a.hook(r,s,'user-prompt-submit');a.hook(r,s,'stop');old=seen(a,s);q=Once(a,now())
 child=a.hook(r,s,'waiter','Stop',more=dict(XDG_RUNTIME_DIR=str(q.folder)),ms=12000)
 rc=child.wait(75);ms=q.ms();delta=seen(a,s)-old;err=child.stderr.read();out=child.stdout.read();q.done.set();q.server.close();a.stop()
 print('RENEW',v,ms,rc,delta,err[:80],out[:80],q.refused,'polls',q.polls,'frames',q.frames[:48]);return 11900 <= ms < 12500 and rc==0 and 11900<=delta<12500 and not err and not out and q.refused and q.polls[-1]>=11900
assert all([run(v) for v in ['base','head']])
