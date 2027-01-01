import os,subprocess as sp,time,sys
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'test/keys/program'))
from side import Side
cmd=Path.cwd()/'rust/target/debug/squeal'; tmp=Path(os.environ['TMPDIR'])/'hourcheck'
files={'package.json':'{"type":"module"}','vitest.config.mjs':"export default {test:{cache:false,include:['*.test.mjs']}};",'a.test.mjs':"""import {it} from 'vitest';import fs from 'node:fs';it('works',()=>{let p='out/d/fixed';fs.existsSync(p);fs.writeFileSync(p,String(process.hrtime.bigint()));fs.readFileSync(p);fs.appendFileSync('../runs','x')});"""}
side=Side('head',[str(cmd)],tmp,files,{'baseline':{'onStart':'lookup-then-run-missing'}},{'GIT_NO_REPLACE_OBJECTS':'1'},{'node_modules/vitest':(Path.cwd()/'node_modules/vitest').resolve()},ignored='out/\nnode_modules/\n'); (side.root/'out/d').mkdir(parents=True)
try:
    side.cli('start');print(side.log[-1]);start=time.monotonic()
    for sec in [9,40,47]:
        time.sleep(max(0,start+sec-time.monotonic()))
        for args in [['status'],['status','a.test.mjs'],['status','--full']]:
            out=sp.run([cmd,*args],cwd=side.root,env=side.shell,capture_output=True,text=True,timeout=20)
            print('CLISTATUS',sec,args,len((tmp/'runs').read_text()),out.returncode,out.stdout[-2500:],out.stderr[-200:])
finally:side.stop()
