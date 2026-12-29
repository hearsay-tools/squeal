# Same size overwrite of a settled FILE, clock set back to exactly its old ctime.
import os,time,sys,json
fd=os.open(sys.argv[1],os.O_WRONLY); b=os.fstat(fd)
real=time.time_ns();mono=time.monotonic_ns()
try:
    time.clock_settime_ns(time.CLOCK_REALTIME,b.st_ctime_ns-1_000_000_000); os.pwrite(fd,b"y",0)
    time.clock_settime_ns(time.CLOCK_REALTIME,b.st_ctime_ns); os.pwrite(fd,sys.argv[2].encode(),0)
    a=os.fstat(fd)
finally:
    time.clock_settime_ns(time.CLOCK_REALTIME,real+time.monotonic_ns()-mono)
f=lambda s:[s.st_dev,s.st_ino,s.st_size,s.st_mtime_ns,s.st_ctime_ns]
print("MATCH" if f(a)==f(b) else "DIFFERENT",json.dumps([f(b),f(a)]),open(sys.argv[1]).read())
