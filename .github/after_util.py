import os,signal,time
from pathlib import Path
def kill(s):
    """SIGKILL of this world's daemon and what it started."""
    n=0
    for d in Path('/proc').iterdir():
        if d.name.isdigit() and int(d.name)!=os.getpid():
            try: env=(d/'environ').read_bytes()
            except OSError: continue
            if b'HOME='+str(s.home).encode()+b'\0' in env:
                try: os.kill(int(d.name),signal.SIGKILL); n+=1
                except OSError: pass
    print('KILLED',n,flush=True)
