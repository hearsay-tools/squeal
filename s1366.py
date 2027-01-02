# s1366.py <squeal> <label>: a Vitest project whose configuration writes the same module at each load, in a new worktree; the loads, the answers
import os,shutil,subprocess as sp,sys,tempfile,time
SQ,L=sys.argv[1:3];H=os.path.realpath(tempfile.mkdtemp(prefix='s-',dir=os.environ['TMPDIR']));P=H+'/repo';os.makedirs(P);os.symlink(os.environ['NM'],P+'/node_modules')
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H,XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ.get('RH',''))
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
def put(n,t):open(P+'/'+n,'w').write(t)
put('package.json','{"type":"module","devDependencies":{"vitest":"4"}}');put('.gitignore','node_modules\n');put('squeal.config.json','{"coverage":{"enabled":false}}')
put('vitest.config.mjs',f"import fs from 'node:fs';fs.appendFileSync({H+'/loads'!r},process.pid+'\\n');await new Promise(r=>setTimeout(r,300));fs.writeFileSync('made.mjs','export const v=1;\\n');export default {{}};")
''
put('a.mjs','export const a=1;\n')
put('a.test.mjs',"import {it,expect} from 'vitest';import {v} from './made.mjs';import {a} from './a.mjs';it('x',()=>expect(v+a).toBe(2));")
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
loads=lambda:len(set(open(H+'/loads').read().split())) if os.path.exists(H+'/loads') else 0
try:
 b=time.time();run(SQ,'start')
 r=run(SQ,'status','--wait','16000','a.test.mjs');o=[('new worktree',r.returncode,round(time.time()-b,1),loads())]
 for v,w in((2,1),(1,0)):
  put('a.mjs',f'export const a={v};\n');b=time.time();r=run(SQ,'status','--wait','16000','a.test.mjs');o.append((f'edit to {"bad" if w else "good"}',r.returncode,round(time.time()-b,1),loads()))
 time.sleep(6);print(L,o,'after 6 s of rest:',loads(),'processes that loaded the configuration',flush=True)
finally:
 run(SQ,'stop');shutil.rmtree(H,ignore_errors=True)
