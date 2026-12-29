import os,sys,pathlib,tempfile,subprocess,json,time,shutil
side=sys.argv[1];repeat=int(sys.argv[2]);repo=pathlib.Path.cwd();bundle=repo/'plugins/claude-code';binary=repo/'review-art/squeal'
cli=['node',str(bundle/'dist/cli/squeal.mjs')] if side=='stable' else [str(binary)]
vitest=repo/'node_modules/vitest/vitest.mjs'
def current_pass(s):
 return s.get('testFileCounts',{}).get('current')==1 and s.get('knownFailureCounts',{}).get('current',0)==0 and not s.get('knownFailures') and s.get('breakdown',{}).get('currentByOutcome',{}).get('fail',0)==0 and s.get('breakdown',{}).get('fileLevelByOutcome',{}).get('fail',0)==0
for case in ['a-readonly','b-directory','c-parent-removed','d-parent-read','e-native-output','f-native-ignored','g-native-tracked','h-global-setup']:
 with tempfile.TemporaryDirectory(prefix='sq1136-compare-') as name:
  w=pathlib.Path(name);r=w/'repo';r.mkdir();env={**os.environ,'GIT_NO_REPLACE_OBJECTS':'1','GIT_CONFIG_NOSYSTEM':'1'}
  for k,d in [('HOME','home'),('XDG_RUNTIME_DIR','run'),('XDG_STATE_HOME','state'),('XDG_CACHE_HOME','cache'),('TMPDIR','tmp'),('XDG_CONFIG_HOME','cfg')]:
   (w/d).mkdir(mode=0o700);env[k]=str(w/d)
  env.pop('NODE_OPTIONS',None);env.pop('SQUEAL_OBSERVE',None)
  if side!='stable':env['SQUEAL_RUNNER_HOST']=str(bundle/'dist/cli/squeal.mjs')
  def run(args,cwd=r):return subprocess.run(args,cwd=cwd,env=env,capture_output=True,text=True,timeout=70)
  def status():
   q=run(cli+['status','--json'])
   if q.returncode:raise RuntimeError('status failed '+q.stderr)
   return json.loads(q.stdout)
  def starts():return len((w/'starts').read_text()) if (w/'starts').exists() else 0
  run(['git','init','-q']);(r/'node_modules').symlink_to(repo/'node_modules',target_is_directory=True)
  (r/'package.json').write_text('{"name":"review-fixture","type":"module","private":true}')
  (r/'.gitignore').write_text('node_modules/\ntmp/\n')
  (r/'squeal.config.json').write_text('{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}')
  (r/'tmp').mkdir();(r/'tmp/out.txt').write_text('mine');(r/'tmp/other.txt').write_text('mine');(r/'data.txt').write_text('mine');shutil.copy2(repo/'review-art/addon.node',r/'addon.node')
  config="export default {test:{include:['a.test.mjs'],cache:false,maxWorkers:1"
  if case=='h-global-setup':
   config+=",globalSetup:['./setup.mjs']";(r/'setup.mjs').write_text("import fs from 'node:fs';export default ()=>{if(fs.readFileSync('tmp/out.txt','utf8')!=='mine')throw Error('setup old bytes')};")
  (r/'vitest.config.mjs').write_text(config+"}};")
  body="fs.appendFileSync('../starts','x');"
  if case in ['a-readonly','b-directory','e-native-output','h-global-setup']:body+="fs.mkdirSync('tmp',{recursive:true});"
  if case=='e-native-output':body+="if(addon.read('tmp/out.txt')!=='mine')throw Error('native old bytes');"
  if case in ['f-native-ignored','g-native-tracked']:
   data='tmp/other.txt' if case=='f-native-ignored' else 'data.txt';body+=f"if(addon.read('{data}')!=='mine')throw Error('native input');"
  else:
   body+="fs.writeFileSync('tmp/out.txt','mine');if(fs.readFileSync('tmp/out.txt','utf8')!=='mine')throw Error('bytes');"
  if case=='d-parent-read':body+="if(fs.readFileSync('tmp/other.txt','utf8')!=='mine')throw Error('other');"
  imports="import {it} from 'vitest';import fs from 'node:fs';"
  if case.startswith(('e-','f-','g-')):imports+="import {createRequire} from 'node:module';const addon=createRequire(import.meta.url)('./addon.node');"
  (r/'a.test.mjs').write_text(imports+"it('works',()=>{"+body+"});")
  run(['git','add','--all']);run(['git','-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture'])
  try:
   a=run(cli+['start']);b=run(cli+['status','--wait','15000','--json','a.test.mjs']);time.sleep(.4);before=status();starts_before=starts()
   cold=w/'cold';shutil.copytree(r,cold,symlinks=True)
   for root in [r,cold]:
    p=root/'tmp/out.txt'
    if case=='a-readonly':p.chmod(0o444)
    elif case=='b-directory':p.unlink();p.mkdir()
    elif case in ['c-parent-removed','d-parent-read']:shutil.rmtree(root/'tmp')
    elif case=='e-native-output' or case=='h-global-setup':p.write_text('other')
    elif case=='f-native-ignored':(root/'tmp/other.txt').write_text('other')
    elif case=='g-native-tracked':(root/'data.txt').write_text('other')
   plain=run(['node',str(vitest),'run','--maxWorkers=1'],cwd=cold)
   time.sleep(5);after=status();starts_after=starts()
   wait=json.loads(b.stdout) if b.stdout.startswith('{') else {}
   row={'side':side,'repeat':repeat,'case':case,'startCode':a.returncode,'waitCode':b.returncode,'beforeCurrentPass':current_pass(before),'startsBefore':starts_before,'startsAfter':starts_after,'afterCurrentPass':current_pass(after),'coldPass':plain.returncode==0,'coldCode':plain.returncode,'afterCounts':after.get('testFileCounts'),'afterFailures':after.get('knownFailureCounts'),'afterBreakdown':after.get('breakdown'),'beforeCounts':before.get('testFileCounts'),'beforeWait':wait.get('wait'),'coldTail':(plain.stdout+plain.stderr)[-2300:]}
   # Keep public rows portable, with no machine-specific fixture names.
   print('COMPARISON',json.dumps(row).replace(str(w),'<fixture>').replace(str(repo),'<checkout>'),flush=True)
  finally:run(cli+['stop','--until-start'])
