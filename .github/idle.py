from w import *
import traceback
case=sys.argv[1]; ci=case.endswith('ci');large='large' in case
conf=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False))
if ci:conf.update(shared=dict(ref='refs/squeal',lookAgain=dict(everySeconds=1,forSeconds=120)))
# A new name in a subfolder, or a name absent in the teacher and present in the idle one.
# Only the teacher reads these at first. The ordinary reader of data/ is flat.
name='test/reader.test.mjs'; control='test/control.test.mjs'; src='src/mode.mjs'
prefix='wide/'+('q'*210+'/')*8
many=2650 if large else 0
files={'data/nested/k':'hi',src:'export default 0;\n',control:T+"it('control',()=>{});",'wide/k':'hi'}
s=World('idle',files,conf,trees=3); root=s.trees[0]
code=T+'''import fs from 'node:fs'; import mode from '../src/mode.mjs';
it('peer-reader',()=>{
 let names=fs.readdirSync('data',{recursive:mode===1});
 let bad=false;
 if(mode===1){
   bad=fs.existsSync('only-here');
   for(let i=0;i<COUNT;i++){if(fs.existsSync('PREFIX'+i))bad=true;}
 }
 fs.appendFileSync('TRACE',process.cwd()+' '+mode+' '+Date.now()+'\\n');
 expect(bad).toBe(false);
},30000);
'''.replace('COUNT',str(many)).replace('PREFIX',prefix).replace('TRACE',str(s.b/'ran'))
s.put(name,code);s.put('only-here','ok');s.g('add','.');s.g('commit','-qm','idle')
for i in [1,2]:
 s.put(name,code,i);s.put(src,'export default '+str(i+1)+';\n',i);s.g('add','.',w=i);s.g('commit','-qm','peer'+str(i),w=i)
log('COMMITS',[s.g('rev-parse','HEAD',w=i) for i in range(3)])
def stamp():return s.q("select key,length(value),substr(value,1,100) from meta where key glob 'observed.*' or key glob 'dev.inventory.*'")
def keys(i=0):return s.q('select path,key from test_file_keys where worktree_id=? order by path',s.id(i))
def state(tag):
 c,o,e,d=s.sq('why','peer-reader','--json');j=json.loads(o);a=j.get('knownState') or {};k=keys();out=(k,c,a.get('outcome'),a.get('validity'),a.get('summary'));log('WHY',tag,out,'origin',a.get('origin'));return out
def wait(i,seconds=75):
 d=s.until({name:'pass',control:'pass'},seconds,w=i);log('WAIT',i,d,s.store(i));
 if d is None:log('BAD',s.sq('status','--full',w=i)[:3]);s.dump();raise RuntimeError('not settled '+str(i))
def count(i):return sum(l.startswith(str(s.trees[i])+' ') for l in (s.b/'ran').read_text().splitlines()) if (s.b/'ran').exists() else 0
def stop():
 for i in (2,1,0):log('STOP',i,s.sq('stop',w=i)[:2])
def seed(order):
 for i in order:s.start(i);wait(i)
 time.sleep(2)
def move(tag,key,text):
 old=keys();n=count(0);s.put(key,text);t=time.monotonic()
 while time.monotonic()-t<35:
  if count(0)>n and keys() and keys()!=old and s.store().get(name)=='pass':break
  time.sleep(.15)
 time.sleep(.8);z=state(tag);log('EDIT',tag,'ran',count(0)-n,'seconds',round(time.monotonic()-t,2));check(count(0)>n and z[0]!=old and z[1:4]==(0,'pass','current'),tag)
 return z
try:
 if ci:
  s.start();wait(0);time.sleep(2);log('DONOR',state('donor'));log('STOP',s.sq('stop')[:2]);dest=s.b/'ci.gz';out=s.sq('export','--out',dest);log('EXPORT',out[:3]);assert out[0]==0
  up=s.b/'up.git';s.g('clone','-q','--bare',root,up);s.g('remote','add','origin',up);s.g('fetch','-q','origin');s.g('remote','set-head','origin','--auto');out=s.sq('ci','publish',dest);log('PUBLISH',out[:3]);assert out[0]==0
  s.state.rename(s.b/'donor')
 seed([0,2,1]);log('FLAT',stamp(),state('flat'))
 if ci:check(len(s.q('select path from import_rekeys where worktree_id=?',s.id()))>0,'CI compared',s.q('select path,refused from import_rekeys where worktree_id=?',s.id()))
 before=count(1);s.put(src,'export default 1;\n',1);t=time.monotonic()
 while time.monotonic()-t<65 and (count(1)==before or not any('recursive.' in k for k,n,text in stamp())):time.sleep(.25)
 wait(1);time.sleep(4);wait(0);log('TAUGHT',stamp(),[count(i) for i in range(3)]);check(any('recursive.' in k for k,n,text in stamp()),'recursive');
 if large:check(any(k.startswith('observed.') and n>4194304 for k,n,text in stamp()),'over budget')
 for phase in ('live','restart'):
  if phase=='restart':stop();seed([0,1,2]);log('AFTER RESTART',stamp())
  move(phase+'-dir','data/nested/'+phase,'x');move(phase+'-one','only-here',phase)
  if large:move(phase+'-big',prefix+('2649' if phase=='live' else '2648'),'new')
  warm=state(phase);log('RUNS',s.runs(w=0));stop();s.state.rename(s.b/('warm-'+phase));seed([1,2,0]);fresh=state('fresh '+phase);check(fresh==warm,'fresh keys and why '+phase);log('FRESH',stamp())
except Exception:traceback.print_exc();bad.append('exception');s.dump()
finally:stop()
end()
