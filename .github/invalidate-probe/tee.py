import sys,subprocess,threading,time,json,os
log=open(sys.argv[1],'a',buffering=1); cmd=sys.argv[2]; n=os.getpid()
p=subprocess.Popen(['sh','-c',cmd],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
def pump(src,dst,d):
    head=b'';size=0;t=None
    while True:
        b=os.read(src,1<<16)
        if not b: break
        try: os.write(dst,b) if len(b)<4096 else [dst_all(dst,b)]
        except OSError: break
        now=time.time()
        for i,part in enumerate(b.split(b'\n')):
            if i:
                log.write(json.dumps(dict(at=t or now,end=now,d=d,n=size,pid=n,head=head[:260].decode('utf8','replace')))+'\n'); head=b'';size=0;t=None
            if part:
                t=t or now; size+=len(part)
                if len(head)<260: head+=part[:260]
    try: os.close(dst)
    except OSError: pass
def dst_all(dst,b):
    while b: b=b[os.write(dst,b):]
log.write(json.dumps(dict(at=time.time(),d='open',pid=n,head=cmd[:200]))+'\n')
a=threading.Thread(target=pump,args=(0,p.stdin.fileno(),'>'),daemon=True); a.start()
pump(p.stdout.fileno(),1,'<'); rc=p.wait()
log.write(json.dumps(dict(at=time.time(),d='closed',pid=n,head=str(rc)))+'\n'); os._exit(rc if rc>=0 else 128-rc)
