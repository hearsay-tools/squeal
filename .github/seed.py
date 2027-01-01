from first import *
import random,itertools,concurrent.futures as cf

def hook(x,w,start=False):
 event='SessionStart' if start else 'UserPromptSubmit';name='session-start' if start else 'user-prompt-submit'
 data=json.dumps(dict(cwd=str(w),session_id='probesession'+w.name,hook_event_name=event,source='startup',prompt='go on'))
 rc,text=x.cli('hook','claude-code',name,root=w,inp=data);assert rc==0,(rc,text);return text.replace('\\n','\n')
def votes(x,w,word):
 sleep(.26); texts=[hook(x,w),hook(x,w)]; lines=[l for t in texts for l in t.splitlines() if 'b.test.mjs' in l and 'answer' in l];words=[k for l in lines for k in ('FAIL','PASS') if k+'  ' in l]
 if words!=[word]:log('VOTES',x.i,word,words,[t[:600] for t in texts]);return False
 return True

def oracle(x,w,tag):
 dest=x.d/(tag+'-'+w.name);x.git('clone','-q','--local',str(w),str(dest));x.deps(dest)
 for p in x.files:shutil.copy(w/p,dest/p)
 (dest.parent/'oracletrace').touch()
 out=dest.parent/(dest.name+'.json')
 r=sp.run(['node',str(V/'vitest.mjs'),'run','--reporter=json','--outputFile='+str(out)],cwd=dest,env=x.env|dict(ORACLE_TRACE=str(dest.parent/'oracletrace')),text=True,capture_output=True,timeout=25)
 assert out.exists(),(r.returncode,r.stdout[-500:],r.stderr[-500:]); tests=json.loads(out.read_text())['testResults']; results={P(f['name']).name:a['status'] for f in tests for a in f['assertionResults']}
 assert results and set(results.values())<={'passed','failed'},(results,r.stderr[-500:]);return {k:v[:-2] for k,v in results.items()}
def compare(rows,expected):
 got={r[0]:r[1] for r in rows if r[2]=='current' and not r[3] and r[1]==r[4]};assert got==expected,(got,expected,rows)

def check(x,w,tag,inject=False):
 expected=oracle(x,w,tag);rows=x.state(w);compare(rows,expected)
 if inject:
  assert expected['b.test.mjs']=='fail';wrong=[(r[0],'pass',r[2],r[3],'pass',*r[5:]) if r[0]=='b.test.mjs' else r for r in rows]
  try:compare(wrong,expected)
  except AssertionError:log('FAULT caught false current pass at the actual failing key',x.i)
  else:raise ValueError('missed fault')

def audit(x):
 # The setup and test processes log their own overlap as it happens, not at cleanup.
 assert not x.find('overlap'),x.events()
 if x.kind=='slow':
  if len(x.find('open'))!=len(x.find('ready')):log('SLOW setup interrupted',x.i,x.events())
  for _,p,k in x.events():
   if k.startswith('body:') and not any(q==p and y=='done:'+k[5:] for _,q,y in x.events()):log('SLOW interrupted',x.i,k,p,x.events())

def one(case):
 i,kind,machine,phase,dual,gap=case;x=Trial('head',kind,machine,phase if phase!='last' else 'after',2100);x.i=i
 # Separate trace for each worktree and oracle, and detect live predecessors before starting.
 checkjs="""
const guard=(start,finish)=>{const a=new Set();for(const line of fs.readFileSync(TRACE,'utf8').trim().split('\\n')){let [,p,k]=line.split(' ');if(k?.split(':')[0]===start)a.add(p);if(k?.split(':')[0]===finish)a.delete(p)}for(const p of a){try{if(fs.readFileSync('/proc/'+p+'/stat','utf8').split(') ')[1][0]!=='Z')mark('overlap')}catch{}}};
""".replace('TRACE',repr(str(x.trace)))
 trace=repr(str(x.trace));dst='(process.env.ORACLE_TRACE||'+trace+')'
 x.files['setup.mjs']=x.files['setup.mjs'].replace(trace,dst)
 checkjs=checkjs.replace(trace,dst);x.common=x.common.replace(trace,dst)+checkjs
 setup=x.files['setup.mjs'].replace("mark('open')", "guard('open','ready');guard('body','done');mark('open')")
 setup=setup.replace('export default',checkjs+'export default');(x.a/'setup.mjs').write_text(setup)
 def body(name,bad=False,delay=None):return x.body(name,bad,delay).replace("mark('body:","guard('body','done');guard('open','ready');mark('body:")
 f=x.a/'b.test.mjs';orig=body('init');put(f,orig);x.commit();success=True
 try:
  if dual:
   w=x.d/'b';x.git('worktree','add','-qb','peer',str(w));x.roots.append(w);x.deps(w);(x.d/'btrace').touch()
   for fn in ['setup.mjs','b.test.mjs']:
    p=w/fn;put(p,p.read_text().replace(str(x.trace),str(x.d/'btrace')).replace(':init',':peer'))
   hook(x,w,True)
  first=hook(x,x.a,True);target=dict(setup='open',test='body:init',down='down:init',last='done:init')[phase];wait(lambda:x.find(target),22);sleep(.10 if phase=='last' else .04)
  put(f,body('transient',False,0));sleep(.16);put(f,orig);undo=ms();x.commit();sleep(max(0,(undo+gap-ms())/1000));at=ms();put(f,body('red',True,0))
  wait(lambda:x.current(at),24);ok=votes(x,x.a,'FAIL');success &= ok
  # Run an independent copy. Its marker writes are redirected by choosing a separate
  # log at runtime for oracle executions (set before creating this fixture).
  check(x,x.a,'bad',i in (0,1));at2=ms();put(f,body('green',False,0));wait(lambda:x.current(at2),24);success &= votes(x,x.a,'PASS');check(x,x.a,'fixed')
  if dual:
   wait(lambda:x.state(w) and x.state(w)[0][2]=='current',12);check(x,w,'peer');assert not any('FAIL  ' in l and 'b.test.mjs' in l for l in hook(x,w).splitlines())
   assert 'overlap' not in (x.d/'btrace').read_text()
  if machine:assert (x.d/'starts').exists(),'missing guest'
  audit(x);log('SEQ',*case,'votes',int(success),'starts',len(x.find('open')),'orig done',len(x.find('done:init')),'runs',len(x.runs()),'current',x.state()[0][1]);return int(success)
 except Exception:
  log('ERROR',case,traceback.format_exc());x.dump();return -1
 finally:x.stop()

if __name__=='__main__':
 r=random.Random(13531322);specs=list(itertools.product(('named','slow','ordinary'),(False,True),('setup','test','down','last'),(False,True)))*2;r.shuffle(specs)
 cases=[(i,*s,r.randint(200,3000)) for i,s in enumerate(specs)];cases=cases if sys.argv[1]=="0" else cases[:2]
 res=[]
 with cf.ThreadPoolExecutor(3) as pool:
  for n in range(0,len(cases),6):
   res.extend(pool.map(one,cases[n:n+6]))
   if res.count(-1)>=4 or res.count(0)>=4:break
 log('TOTAL',len(res),'ok',res.count(1),'vote differences',res.count(0),'errors',res.count(-1));assert min(res)==1
