"""t.py <binary> <files> <seconds> [runner]: named waits one after another in a first pass."""
import json,os,re,random,shutil,subprocess as sp,sys,tempfile,time
from pathlib import Path
B,N,S=sys.argv[1],int(sys.argv[2]),float(sys.argv[3]); R=sys.argv[4] if len(sys.argv)>4 else "node"
REPO=Path(os.environ["REPO"])
d=Path(tempfile.mkdtemp(prefix="blk-",dir=os.environ["WORK"])); w=d/"w"; (d/"tmp").mkdir()
for f in("src","tests"):(w/f).mkdir(parents=True)
ext={"node":"mjs","jest":"cjs"}[R]; rng=random.Random(7); tr=d/"trace"
env={**os.environ,"TMPDIR":str(d/"tmp"),"PROBE_TRACE":str(tr),"SQUEAL_RUNNER_HOST":os.environ["HOSTJS"],"CLAUDE_PROJECT_DIR":str(w)}
for a in("AUTHOR","COMMITTER"): env[f"GIT_{a}_NAME"]="r"; env[f"GIT_{a}_EMAIL"]="r@example.test"
(w/"package.json").write_text('{"name":"x","version":"1.0.0","private":true}'); (w/".gitignore").write_text("node_modules\n.scratch/\n")
for n in range(N):
    ms=rng.choice([2,5,10,20,40,80,150,300])
    if R=="node":
        (w/f"src/m{n:03}.mjs").write_text("export const N=1;\n")
        (w/f"tests/t{n:03}.test.mjs").write_text(f"import {{test}} from 'node:test';import fs from 'node:fs';import assert from 'node:assert';import {{N}} from '../src/m{n:03}.mjs';const t=p=>fs.appendFileSync(process.env.PROBE_TRACE,JSON.stringify({{id:{n},p,at:Date.now()/1000}})+'\\n');test('t',async()=>{{t('start');await new Promise(r=>setTimeout(r,{ms}));t('end');assert.equal(N,1)}});\n")
    else:
        (w/f"src/m{n:03}.cjs").write_text("exports.N=1;\n")
        (w/f"tests/t{n:03}.test.cjs").write_text(f"const fs=require('fs');const {{N}}=require('../src/m{n:03}.cjs');const t=p=>fs.appendFileSync(process.env.PROBE_TRACE,JSON.stringify({{id:{n},p,at:Date.now()/1000}})+'\\n');test('t',async()=>{{t('start');await new Promise(r=>setTimeout(r,{ms}));t('end');expect(N).toBe(1)}});\n")
c={"vitest":{"exclude":["**/*"]},"runner":{"tierSize":4},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":False}}
if R=="node": c["nodeTest"]=[{"name":"app","node":shutil.which("node"),"include":["tests/*.test.mjs"],"env":{"CFG":"1","PROBE_TRACE":str(tr)}}]
else:
    c["jest"]=[{"name":"app","config":"jest.config.cjs","include":["tests/*.test.cjs"]}]
    (w/"jest.config.cjs").write_text("module.exports={testEnvironment:'node',testMatch:['<rootDir>/tests/*.test.cjs'],cache:false};\n")
(w/"squeal.config.json").write_text(json.dumps(c)); (w/"node_modules").symlink_to(os.environ.get("NM",str(REPO/"node_modules")))
g=lambda*a:sp.run(["git",*a],cwd=w,env=env,check=True,capture_output=True)
g("init","-qb","main"); g("add","-A"); g("commit","-qm","i")
def cli(*a,**k): return sp.run([B,*a],cwd=w,env=env,capture_output=True,text=True,**k)
rows=lambda:[json.loads(l) for l in tr.read_text().splitlines()] if tr.exists() else []
try:
    r=cli("start"); print("start",r.returncode,r.stdout[-200:],r.stderr[-200:]); t=time.time(); k=0; got=[]
    M=os.environ["MODE"]; done=0
    names=lambda ns:[f"tests/t{n:03}.test.{ext}" for n in ns]
    def ask(ns):
        global done
        b=time.time(); r=cli("status","--wait",str(int(S*1000)),*names(ns)); e=time.time()
        at={}
        for x in rows():
            if x["p"]=="end" and x["at"]<e: at[x["id"]]=x["at"]
        done=max(done,len(at)); miss=[n for n in ns if n not in at]
        got.append((e-max(max(at[n] for n in ns),b) if not miss else -1, e-b, len(at), r.returncode))
    def loop(seed):
        own=random.Random(seed)
        while time.time()-t<S and done<N: time.sleep(.3); ask([own.randrange(N)])
    if M=="all": time.sleep(.3); ask(range(N))
    elif M[:4]=="edit":
        # An agent edits every 6 s and calls a tool each 100 ms; "edit": beside a wait for all.
        import threading,uuid
        sid=str(uuid.uuid4()); go=[True]; told=[]
        def hook(name,ev,**x):
            r=cli("hook","claude-code",name,input=json.dumps(dict(session_id=sid,transcript_path=str(d/"tr.jsonl"),cwd=str(w),permission_mode="default",hook_event_name=ev,**x)))
            try: return json.loads(r.stdout)["hookSpecificOutput"]["additionalContext"]
            except Exception: return r.stdout+r.stderr
        def tool(name,p): return hook("post-tool-batch","PostToolBatch",tool_calls=[dict(tool_name=name,tool_input={"file_path":str(w/p)},tool_use_id=str(uuid.uuid4()),tool_output="ok",tool_output_error=False)])
        def all_():
            while go[0]: ask(range(N))
        hook("session-start","SessionStart",source="startup")
        if M=="edit": th=threading.Thread(target=all_); th.start()
        time.sleep(8); own=random.Random(3).sample(range(N),5)
        for n in own:
            seen={x["id"] for x in rows() if x["p"]=="end"}; p=f"src/m{n:03}.{ext[-3:]}"
            (w/p).write_text("export const N=2;\n" if R=="node" else "exports.N=2;\n"); b=time.time()
            out=tool("Edit",p)
            while not re.search(rf"FAIL\s+(?:\[\S+\]\s+)?tests/t{n:03}\.",out) and time.time()-b<30: time.sleep(.1); out=tool("Read",p)
            last=out; told.append((round(time.time()-b,2),n in seen,len(seen))); time.sleep(max(0,6-(time.time()-b)))
        go[0]=False
        print("ROW EDIT",json.dumps(dict(v=os.environ["V"],runner=R,mode=M,told=[x[0] for x in told],middle=sorted(x[0] for x in told)[2],longest=max(x[0] for x in told),ran_before=[x[1] for x in told],done=[x[2] for x in told],last=last[:160])),flush=True)
        if M=="edit": th.join()
    elif M[0]=="h": time.sleep(5); ask(range(N-int(M[1:]),N))
    elif M!="none":
        import threading
        ts=[threading.Thread(target=loop,args=(i,)) for i in range(int(M))]; [x.start() for x in ts]; [x.join() for x in ts]
    during=sorted(g[0] for g in got if g[2]<N); m=lambda v:round(v[len(v)//2],2) if v else None
    while len({x["id"] for x in rows() if x["p"]=="end"})<N and time.time()-t<S+100: time.sleep(.5)
    ends=[x["at"] for x in rows()]
    print("ROW",json.dumps(dict(v=os.environ["V"],runner=R,files=N,waits=len(got),during=len(during),middle=m(during),longest=round(max([g[0] for g in got] or [0]),2),codes=sorted({g[3] for g in got}),mode=M,pass_s=round(max(ends)-t,1))))
    print("pass so far",round(time.time()-t,1),"done",done)
finally:
    print("stop",cli("stop").returncode)
print(d)
