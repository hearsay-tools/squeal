# Read-only debugger trace. Pause once at the requested function while the driver edits the project.
import gdb, os, time
from pathlib import Path
home=Path(os.environ['HOME'])
pid=gdb.selected_inferior().pid
addr=int(open('/proc/%d/maps'%pid).readline().split('-')[0],16)
log=open(home/'trace','a',buffering=1)
class Mark(gdb.Breakpoint):
 def __init__(self,pos,tag):
  super().__init__('*0x%x'%(addr+int(pos,16)),internal=True)
  self.tag=tag
 def stop(self):
  print('%.6f'%time.monotonic(),self.tag,file=log)
  if (home/('arm-'+self.tag)).exists() and not (home/'go').exists():
   (home/'here').touch()
   end=time.monotonic()+7
   while not (home/'go').exists() and time.monotonic()<end:time.sleep(.002)
  return False
marks=[Mark(*line.split()) for line in (home/'marks').read_text().splitlines()]
