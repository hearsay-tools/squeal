"""Throwaway public-hook comparison: exact stable, beta.255, repaired tree."""
import argparse,json,os,shutil,subprocess,tempfile,time
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('stable');p.add_argument('beta');p.add_argument('fixed');p.add_argument('out');a=p.parse_args()
base=Path(tempfile.mkdtemp(prefix='late-1176-',dir=os.environ['TMPDIR']));out=Path(a.out);out.mkdir(parents=True,exist_ok=True);rows=[]
try:
 for side,entry in [('stable',a.stable),('beta',a.beta),('fixed',a.fixed)]:
  home=base/side/'home';tmp=base/side/'tmp';root=base/side/'repo'
  for d in [home,tmp,root,home/'run']:d.mkdir(parents=True,exist_ok=True)
  env={'PATH':os.environ['PATH'],'HOME':str(home),'TMPDIR':str(tmp),'XDG_RUNTIME_DIR':str(home/'run'),'XDG_CONFIG_HOME':str(home/'.config'),'XDG_CACHE_HOME':str(home/'.cache'),'XDG_DATA_HOME':str(home/'data'),'LANG':'C.UTF-8','GIT_CONFIG_NOSYSTEM':'1','GIT_NO_REPLACE_OBJECTS':'1','CLAUDE_PLUGIN_DATA':str(home/'plugin')}
  env['CLAUDE_PLUGIN_ROOT']=str(Path(entry).resolve().parents[2] if side=='stable' else (Path.cwd()/'plugins/claude-code' if side=='fixed' else Path(entry).resolve().parents[1]));os.chmod(home/'run',0o700)
  cmd=['node',str(Path(entry).resolve())] if side=='stable' else [str(Path(entry).resolve())]
  def call(label,args,stdin=None,timeout=40,override=None):
   t=time.monotonic();r=subprocess.run((override or cmd)+args,cwd=root,env=env,input=stdin,text=True,capture_output=True,timeout=timeout)
   row={'side':side,'label':label,'args':args,'code':r.returncode,'ms':round((time.monotonic()-t)*1000,3),'stdout':r.stdout.replace(str(base),'<fixture>'),'stderr':r.stderr.replace(str(base),'<fixture>')};rows.append(row);print(json.dumps(row),flush=True);return row
  def hook(label,name,event,session='one',tool='Edit'):
   data={'session_id':session,'cwd':str(root),'hook_event_name':event,'source':'startup','prompt':'edit the tests','tool_name':tool,'tool_input':{'command':'true'},'tool_calls':[{'tool_name':tool}]}
   override=['node',str(Path(entry).resolve().parent.parent/(name+'.mjs'))] if side=='stable' else None
   return call(label,[] if side=='stable' else ['hook','claude-code',name],json.dumps(data),override=override)
  def text(r):
   if not r['stdout']:return ''
   try:return json.loads(r['stdout']).get('hookSpecificOutput',{}).get('additionalContext',r['stdout'])
   except ValueError:return r['stdout']
  def write_test(name,gate=None):
   body="require('node:assert/strict').equal(require('./x.cjs').f(),2);"
   if gate:body="while(!require('node:fs').existsSync('"+gate+"')) await new Promise(r=>setTimeout(r,25));"+body
   (root/name).write_text("require('node:test')('one',async()=>{"+body+"});\n")
  for args in [['init','-qb','main'],['config','user.name','Probe'],['config','user.email','probe@example.invalid']]:subprocess.run(['git']+args,cwd=root,env=env,check=True,capture_output=True)
  config={'nodeTest':[{'name':'unit','include':['*.test.cjs']}],'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}}
  (root/'package.json').write_text('{"name":"probe","private":true}');(root/'squeal.config.json').write_text(json.dumps(config));(root/'x.cjs').write_text('exports.f=()=>2;\n')
  for n in range(3):write_test('x'+str(n)+'.test.cjs')
  for args in [['add','.'],['commit','-qm','fixture']]:subprocess.run(['git']+args,cwd=root,env=env,check=True,capture_output=True)
  try:
   call('start',['start']);smoke=call('smoke',['run','--all','--wait','20000']);snap=call('smoke-status',['status','--full','--json']);assert smoke['code']==0 and json.loads(snap['stdout'])['available'];print('SMOKE_EXECUTED '+side,flush=True)
   for session in ['one','two']:
    hook('register-'+session,'session-start','SessionStart',session);hook('prompt-'+session,'user-prompt-submit','UserPromptSubmit',session)
   hook('register-reader','session-start','SessionStart','reader');hook('prompt-reader','user-prompt-submit','UserPromptSubmit','reader')
   hook('reader-before','pre-tool-use','PreToolUse','reader','Read')
   # Existing duration, multiple files, edit reported through Bash. Both consumers own it.
   for session in ['one','two']:hook('writer-before-'+session,'pre-tool-use','PreToolUse',session,'Bash')
   for n in range(3):write_test('x'+str(n)+'.test.cjs','done-known')
   time.sleep(3)
   for session in ['one','two']:
    first=hook('known-late-'+session,'post-tool-batch','PostToolBatch',session,'Bash')
    repeat=hook('known-repeat-'+session,'post-tool-batch','PostToolBatch',session,'Read')
    if side in ['stable','fixed']:
     assert 'after your edit at revision' in text(first),(side,first)
     assert 'after your edit at revision' not in text(repeat),(side,repeat)
   reader=hook('reader-late','post-tool-batch','PostToolBatch','reader','Read')
   if side=='fixed':assert 'your edit' not in text(reader),(side,reader)
   call('known-running',['status','--full','--json'])
   (root/'done-known').write_text('done');call('known-settled',['status','--wait','12000','--json','.'])
   for session in ['one','two']:hook('silent-prompt-before-closure-'+session,'user-prompt-submit','UserPromptSubmit',session,'Read')
   for session in ['one','two']:
    caught=hook('known-caught-'+session,'post-tool-batch','PostToolBatch',session,'Read');again=hook('known-caught-repeat-'+session,'post-tool-batch','PostToolBatch',session,'Read')
    if side in ['stable','fixed']:
     assert 'with no new failure' in text(caught),(side,caught)
     assert 'with no new failure' not in text(again),(side,again)
   reader=hook('reader-caught','post-tool-batch','PostToolBatch','reader','Read')
   if side=='fixed':assert 'your edit' not in text(reader) and 'with no new failure' not in text(reader),(side,reader)
   # An on-time edit remains free of late/caught-up alerts.
   for session in ['one','two']:hook('timely-before-'+session,'pre-tool-use','PreToolUse',session)
   for n in range(3):write_test('x'+str(n)+'.test.cjs')
   call('timely-settled',['status','--wait','12000','--json','.'])
   for session in ['one','two']:
    timely=hook('timely-'+session,'post-tool-batch','PostToolBatch',session,'Edit')
    assert 'after your edit at revision' not in text(timely),(side,timely)
    assert 'with no new failure' not in text(timely),(side,timely)
   # An added test has no measured duration. Its first run needs the 60 s fallback.
   hook('unmeasured-before','pre-tool-use','PreToolUse','one')
   write_test('new.test.cjs','done-new');time.sleep(68)
   first=hook('unmeasured-late','post-tool-batch','PostToolBatch','one','Edit')
   if side in ['stable','fixed']:assert 'after your edit at revision' in text(first),(side,first)
   call('unmeasured-running',['status','--full','--json']);(root/'done-new').write_text('done');call('unmeasured-settled',['status','--wait','12000','--json','.'])
   caught=hook('unmeasured-caught','post-tool-batch','PostToolBatch','one','Read')
   if side in ['stable','fixed']:assert 'with no new failure' in text(caught),(side,caught)
  finally:call('stop',['stop'])
finally:
 (out/'paired-observations.json').write_text(json.dumps(rows,indent=2)+'\n');shutil.rmtree(base)
