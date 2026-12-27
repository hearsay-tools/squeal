import sys,pathlib as P,time
sys.path.insert(0,str(P.Path.cwd()/'.github/review-235'))
import probe
original=probe.Pair.stop
def checked(self):
 original(self);time.sleep(2)
 rows=probe.command(['ps','-eo','pid,ppid,args'])['out'].splitlines()
 owned=[line for line in rows if str(self.d) in line]
 probe.emit(type='host_cleanup',tag=self.tag,remaining=owned)
probe.Pair.stop=checked
probe.container(sys.argv[1])
