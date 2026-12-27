import subprocess as sp,pathlib as P,os,json
W=P.Path.cwd();c=W/'candidate';src=c/'src/runners/jest/runtime/observe-runtime.cjs';head=src.read_bytes();base=(W/'base/src/runners/jest/runtime/observe-runtime.cjs').read_bytes();out=W/'evidence';out.mkdir(exist_ok=True)
for node in ['pinned','floor']:
 env=os.environ.copy()
 if node=='floor':env['PATH']=str(P.Path(env['NODE_FLOOR']).parent)+':'+env['PATH']
 for tag,data in [('head',head),('base-observer',base)]:
  src.write_bytes(data)
  r=sp.run(['pnpm','exec','vitest','run','test/runners/jest/runtime/failed-setup.test.ts'],cwd=c,env=env,text=True,stdout=sp.PIPE,stderr=sp.PIPE,timeout=600)
  (out/f'run3-{node}-{tag}.txt').write_text(r.stdout+r.stderr);print(json.dumps(dict(node=node,tag=tag,code=r.returncode,output=r.stdout+r.stderr)),flush=True)
src.write_bytes(head)
