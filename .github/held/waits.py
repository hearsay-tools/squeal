"""t.py <binary> <files> <seconds> [runner]: named waits one after another in a first pass."""
import json,os,random,shutil,subprocess as sp,sys,tempfile,time
from pathlib import Path
B,N,S=sys.argv[1],int(sys.argv[2]),float(sys.argv[3]); R=sys.argv[4] if len(sys.argv)>4 else "node"
REPO=Path(os.environ["REPO"])
d=Path(tempfile.mkdtemp(prefix="blk-",dir=os.environ["WORK"])); w=d/"w"; (d/"tmp").mkdir()
for f in("src","tests"):(w/f).mkdir(parents=True)
ext={"node":"mjs","jest":"cjs"}[R]; rng=random.Random(7); tr=d/"trace"
env={**os.environ,"TMPDIR":str(d/"tmp"),"PROBE_TRACE":str(tr),"SQUEAL_RUNNER_HOST":os.environ["HOSTJS"],"X":"1"}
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
    while time.time()-t<S:
        n=rng.randrange(N); time.sleep(.3); b=time.time(); r=cli("status","--wait",str(int(S*1000)),f"tests/t{n:03}.test.{ext}"); e=time.time()
        ends=[x["at"] for x in rows() if x["id"]==n and x["p"]=="end" and x["at"]<e]; done=len({x["id"] for x in rows() if x["p"]=="end"})
        got.append((e-max(ends[-1],b) if ends else -1, e-b, done, r.returncode))
        print(f"WAIT {n} took {e-b:.2f} after_last {e-max(ends[-1],b) if ends else -1:.2f} runs {len(ends)} done {done} exit {r.returncode}",flush=True)
        if 0: k+=1; print("  "+"\n  ".join(l for l in r.stderr.splitlines()[:int(os.environ.get('LINES_','40'))]))
        if done>=N: break
    during=sorted(g[0] for g in got if g[2]<N); m=lambda v:round(v[len(v)//2],2) if v else None
    while len({x["id"] for x in rows() if x["p"]=="end"})<N and time.time()-t<S+100: time.sleep(.5)
    ends=[x["at"] for x in rows()]
    print("ROW",json.dumps(dict(v=os.environ["V"],runner=R,files=N,waits=len(got),during=len(during),middle=m(during),longest=round(max(g[0] for g in got),2),codes=sorted({g[3] for g in got}),pass_s=round(max(ends)-t,1))))
    print("pass so far",round(time.time()-t,1),"done",done)
finally:
    print("stop",cli("stop").returncode)
print(d)
