import concurrent.futures,json,os,pathlib,subprocess,tempfile,time,sys
KIND=sys.argv[1]; SHARD=int(sys.argv[2]); SRC=pathlib.Path.cwd(); BIN=SRC/'rust/target/debug/squeal'
NODE=subprocess.check_output(['which','node'],text=True).strip()
def case(index):
 home=pathlib.Path(tempfile.mkdtemp(prefix='rev1136-')); root=home/'repo';root.mkdir()
 env={k:os.environ[k] for k in ['PATH']};env.update(HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home))
 def cli(*args):
  cmd=[NODE,str(SRC/'plugins/claude-code/dist/cli/squeal.mjs')] if KIND=='stable' else [str(BIN)]
  p=subprocess.run(cmd+list(args),cwd=root,env=env,capture_output=True,text=True,timeout=25)
  return dict(code=p.returncode,out=p.stdout,err=p.stderr)
 def put(name,data): (root/name).write_text(data)
 subprocess.run(['git','init','-q'],cwd=root,env=env,check=True)
 (root/'node_modules').mkdir();(root/'node_modules/vitest').symlink_to((SRC/'node_modules/vitest').resolve())
 put('.gitignore','node_modules/\n.tmp/\n');(root/'.tmp').mkdir();put('.tmp/old','old')
 put('package.json','{"type":"module"}')
 config={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}
 put('squeal.config.json',json.dumps(config));put('vitest.config.mjs',"export default {test:{cache:false,include:['*.test.mjs']}};")
 prefix="import {it} from 'vitest';import fs from 'node:fs';import{createRequire}from'node:module';import{execFileSync}from'node:child_process';it('works',()=>{fs.appendFileSync('../starts',Date.now()+'\\n');"
 # The required real case: a generated required module under an ignored parent.
 body="const d=fs.mkdtempSync('.tmp/gen-');fs.writeFileSync(d+'/f.cjs','module.exports=1');if(createRequire(import.meta.url)('./'+d+'/f.cjs')!==1)throw Error('wrong');"
 # Five modes recur across thirty cases, each with a distinct change/request.
 text=prefix+body+"});";put('a.test.mjs',text)
 began=time.monotonic();first=cli('start'); snapshots=[]; errors=[]
 def count():
  p=home/'starts';return len(p.read_text().splitlines()) if p.exists() else 0
 try:
  for target in [5,40,100]:
   while time.monotonic()-began<target: time.sleep(.1)
   snapshots.append({'at':round(time.monotonic()-began,2),'starts':count(),'status':cli('status','--json')})
  mode=index%6
  if mode==0:put('a.test.mjs',prefix+"throw Error('real failure');});")
  elif mode==1:put('a.test.mjs',text+'//edit');time.sleep(2);put('a.test.mjs',text)
  elif mode==2:config['runner']={'tierSize':1};put('squeal.config.json',json.dumps(config))
  elif mode==3:snapshots.append({'action':'retry','reply':cli('retry','a.test.mjs','--reason','environment')})
  elif mode==4:cli('stop');snapshots.append({'action':'restart','reply':cli('start')})
  else:snapshots.append({'action':'force','reply':cli('run','--all','--force','--wait','10000')})
  time.sleep(8)
  snapshots.append({'at':round(time.monotonic()-began,2),'starts':count(),'status':cli('status','--wait','1000','a.test.mjs','--json')})
 except Exception as e: errors.append(str(e))
 finally:
  end=cli('stop','--until-start')
 row={'kind':KIND,'case':index,'mode':index%6,'first':first,'snapshots':snapshots,'errors':errors}
 print('REAL_ROW '+json.dumps(row),flush=True)
 return row
# Ten distinct real daemon series in each of three shards; max five processes at once.
with concurrent.futures.ThreadPoolExecutor(max_workers=5) as pool:
 rows=list(pool.map(case,range(SHARD*10,(SHARD+1)*10)))
pathlib.Path(f'real-{KIND}-{SHARD}.json').write_text(json.dumps(rows,indent=2))
assert not any(r['errors'] for r in rows)
