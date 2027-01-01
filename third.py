from rv import *
import collections,uuid
forms=[('syntax',"w('broken.mjs','export default (;')",'broken.mjs'),('missing',"w('other','')",'missing.mjs'),('folder','', 'dir/absent/x.mjs'),('empty',"fs.mkdirSync(d+'/empty')",'empty'),('noindex',"fs.mkdirSync(d+'/box');w('box/other','')",'box'),('throws',"w('throws.mjs','throw Error(3)')",'throws.mjs'),('missingdep',"w('with.mjs','import \"./absent.mjs\"')",'with.mjs')]
def hook(s,start=False):
 ev='SessionStart' if start else 'PostToolBatch';data=dict(cwd=str(s.r),session_id='rv1337',hook_event_name=ev)
 if start:data['source']='startup'
 else:data['tool_calls']=[dict(tool_name='Read',tool_use_id=str(uuid.uuid4()),tool_input=dict(file_path=str(s.r/'a.test.mjs')))]
 p=sp.run([*s.p.squeal,'hook','claude-code','session-start' if start else 'post-tool-batch'],input=j(data),cwd=s.r,env=dict(s.env,CLAUDE_PLUGIN_ROOT=str(T/s.side),CLAUDE_PROJECT_DIR=str(s.r)),text=True,capture_output=True,timeout=12)
 msg=(p.stdout+'\n'+p.stderr).replace('\\n','\n').strip();heads=re.findall(r'^\s*(FAIL|PASS)\s\s+(\S.*)$',msg,re.M)
 if msg:print('HOOK',s.tag,ev,p.returncode,repr(msg[:800]))
 return heads
def issue(s):
 (s.b/'via').symlink_to(s.out);s.put('loader.mjs',load);pre="import {load} from './loader.mjs';";cases=[]
 for link in ['plain','link']:
  for name,make,path in forms:
   folder=s.out if link=='plain' else s.b/'via'
   code=f"const d=fs.mkdtempSync('{folder}/new-'),w=(n,b)=>fs.writeFileSync(d+'/'+n,b);{make};const value=await load(d+'/{path}');fs.rmSync(d,{{recursive:true}})"
   cases.append((link+'_'+name,code))
 caller=s.spec('a.test.mjs',cases,pre);orig=caller.read_text();
 for n in range(3):s.spec(f'near{n}.test.mjs',[(f'near{n}',"const value=typeof load==='function'?0:2")],pre)
 if not s.start(28):print('INCOMPLETE',s.tag);return
 init=s.now();counts=collections.Counter(a.split(':')[0] for a in s.seen());print('FIRST',s.tag,counts,init)
 assert all(o=='pass' for o,k in init.values());hook(s,True);hook(s)
 before=s.seen();time.sleep(60);print('REST',s.tag,len(s.seen())-len(before),init==s.now());hook(s)
 for phase,text,want in [('break',orig.replace("if(value!==0)","if(value!==2)",1),'fail'),('repair',orig+'\n// repaired\n','pass')]:
  old=s.now();before=s.seen();caller.write_text(text);fresh=s.fresh('a.test.mjs');key=cases[0][0];assert fresh[key]==want
  assert s.wait(lambda:s.now().get(key,('-',))[0]==want,24),s.sq('status','--full')[:900]
  got=[]
  for i in range(9):time.sleep(.55);got.extend(hook(s))
  print('CHANGE',s.tag,phase,key,old[key],s.now().get(key),'fresh',fresh[key],'exec',sum(x.startswith(key+':') for x in s.seen()[len(before):]),'hear',got)
 print('END',s.tag,s.sql('select full_name,t.kind from transitions t join checks c on c.id=t.check_id'))
def alias(s):
 s.put('load.mjs',load);s.spec('only.test.mjs',[('alias_only',f"await load('{s.out}/bad.mjs');const value=await load(['~lib','once.mjs'].join('/'))")],"import {load} from './load.mjs';")
 if not s.start(12):return
 s.edit('alias_only','only.test.mjs','lib/once.mjs',limit=5);print('ALIAS',s.tag,s.sq('status','only.test.mjs')[:420],s.seen())
if __name__=='__main__':
 s=Rig(sys.argv[1],'H',True)
 try:issue(s)
 finally:s.stop()
 run(alias)
