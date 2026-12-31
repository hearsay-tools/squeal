import gdb, os, time
# The inferior is paused at its first instruction. Read only the load base.
pid=gdb.selected_inferior().pid
base=int(open('/proc/%d/maps'%pid).readline().split('-')[0],16)
home=os.environ['HOME']
trace=open(home+'/trace','a',buffering=1)
open(home+'/pid','w').write(str(pid))
class Mark(gdb.Breakpoint):
 def __init__(self, address, name):
  super().__init__('*0x%x'%(base+int(address,16)),internal=True)
  self.name_=name
 def stop(self):
  print(time.monotonic(),self.name_,file=trace)
  if self.name_=='fence' and os.path.exists(home+'/arm') and not os.path.exists(home+'/release'):
   open(home+'/here','w').write(str(time.monotonic()))
   end=time.monotonic()+8
   while not os.path.exists(home+'/release') and time.monotonic()<end: time.sleep(.002)
  return False
marks=[Mark(*line.split()) for line in open(home+'/breaks')]
gdb.execute('handle SIGUSR1 stop noprint nopass')
gdb.execute('''catch signal SIGUSR1
commands
silent
python
open(home+'/here','w').write(str(time.monotonic()))
end=time.monotonic()+8
while not os.path.exists(home+'/release') and time.monotonic()<end: time.sleep(.002)
end
continue
end''')
