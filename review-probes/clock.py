import os,time,sys,json
p=sys.argv[1]
fd=os.open(p,os.O_RDONLY|os.O_DIRECTORY)
before=os.fstat(fd)
real=time.time_ns();mono=time.monotonic_ns()
changed=False
try:
    time.clock_settime_ns(time.CLOCK_REALTIME,before.st_ctime_ns-1_000_000_000)
    changed=True
    early=os.open('early.ignored',os.O_CREAT|os.O_WRONLY,0o644,dir_fd=fd)
    os.close(early)
    # No parent stat between writes: this also exercises multigrain kernels.
    time.clock_settime_ns(time.CLOCK_REALTIME,before.st_ctime_ns)
    f=os.open('late.ignored',os.O_CREAT|os.O_WRONLY|os.O_EXCL,0o644,dir_fd=fd)
    os.close(f)
    after=os.fstat(fd)
except Exception as e:
    print('CLOCK GAP '+repr(e),flush=True)
    sys.exit(3)
finally:
    if changed: time.clock_settime_ns(time.CLOCK_REALTIME,real+time.monotonic_ns()-mono)
fields=lambda s:[s.st_dev,s.st_ino,s.st_mtime_ns,s.st_ctime_ns]
print('CLOCK RAW '+json.dumps({'before':fields(before),'after':fields(after),'realtime_at_start':real,'kernel':os.uname().release}),flush=True)
print('MATCH' if fields(before)==fields(after) else 'DIFFERENT',flush=True)
