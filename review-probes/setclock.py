# Persistent helper, as root: each line is a jump in ns; "end" restores real time.
import sys,time
real=time.time_ns();mono=time.monotonic_ns()
try:
    for l in sys.stdin:
        if l.strip()=="end": break
        time.clock_settime_ns(time.CLOCK_REALTIME,time.time_ns()+int(l)); print("ok",flush=True)
finally:
    time.clock_settime_ns(time.CLOCK_REALTIME,real+time.monotonic_ns()-mono); print("restored",flush=True)
