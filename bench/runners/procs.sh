"""procs.py <out>: every process of the measured project: first and last seen (ms), cpu ms, nice, parent, command."""
import json,os,sys,time
P={}; old=set(); skip=set()
def end(*_): raise KeyboardInterrupt
import signal; signal.signal(signal.SIGTERM,end)
try:
    while True:
        now=time.time()*1000; pids={p for p in os.listdir("/proc") if p.isdigit()}
        for p in pids-skip:
            try:
                s=open(f"/proc/{p}/stat").read(); a=s[s.rindex(")")+2:].split(); c=open(f"/proc/{p}/cmdline").read().replace("\0"," ")
            except OSError: continue
            k=p+":"+a[19]; r=P.get(k)
            if r is None:
                if "/home/user/" not in c and "node" not in c and "git" not in c: 
                    if len(old)>0 and c=="" : skip.add(p)
                    if len(old)==0: skip.add(p)
                    continue
                r=P[k]=dict(from_=now,ppid=a[1],pid=p,cmd=[])
            if c and (not r["cmd"] or r["cmd"][-1]!=c[:260]): r["cmd"].append(c[:260])
            r["to"]=now; r["cpu"]=(int(a[11])+int(a[12]))*10; r["kids"]=(int(a[13])+int(a[14]))*10; r["nice"]=a[16]
        old=pids; skip&=pids; time.sleep(.004)
except KeyboardInterrupt: json.dump(list(P.values()),open(sys.argv[1],"w"))
