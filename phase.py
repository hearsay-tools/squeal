from review1272 import *
import ctypes as C,struct
for tag in ['base','head']:
 p=Project(tag,'look count');d=p.root/'out';d.mkdir();(d/'one').touch();f=p.root/'x.txt';f.write_text('0');p.commit();p.seed();sleep(.4)
 # Each ACCESS group between directory opens/closes is one enumeration, not each descriptor opened by inspect().
 libc=C.CDLL(None,use_errno=True);fd=libc.inotify_init1(os.O_NONBLOCK|os.O_CLOEXEC);assert fd>=0
 assert libc.inotify_add_watch(fd,os.fsencode(d),1|16|32)>=0
 def report(label):
  ev=[]
  try:
   data=os.read(fd,65536)
   while data:
    wd,mask,cookie,n=struct.unpack_from('iIII',data);assert wd>0;data=data[16+n:]; ev.append({32:'O',16:'C',1:'A'}[mask&0x3fffffff])
  except BlockingIOError:pass
  e=''.join(ev); log(p.case,tag,label,round(clock()-start,3),e,e.count('A'),p.sql('select max(number) from revisions'),p.sql("select value from meta where key glob 'dev.ledger.*.folders'"),p.sql('select registered_at from worktrees'))
 start=clock();p.gated();sleep(.75);report('start + quiet')
 for i in range(1,5):f.write_text(str(i));sleep(1);report('held edit '+str(i))
 p.snap('held');p.close();sleep(2.5);report('listing');p.snap('whole');p.run('status',file);report('first status')
 for i in range(5,9):f.write_text(str(i));sleep(1);report('whole edit '+str(i))
 p.run('status',file);report('last status');sleep(32);report('quiet 32s');p.snap('end');p.run('stop');os.close(fd)
