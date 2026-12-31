from w import *
import traceback
A='test/target.test.mjs'; B='test/other.test.mjs'; v='data/value'
conf=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False),runner=dict(tierSize=8,backlogTierSize=8))
pack=Path(os.environ['TMPDIR'])/'packs';helper=Path.cwd()/'rust/target/debug/examples/sync264'
def test(n,idx,b):
 text=T+'''import fs from 'node:fs';it('read',()=>{
 let x;try{x=readFileSync('data/value','utf8')}catch{x='gone'}
 fs.mkdirSync('out/kIDX',{recursive:true});fs.writeFileSync('out/kIDX/file','made');readFileSync('out/kIDX/file');
 fs.appendFileSync('B/trace',Date.now()+' '+process.cwd()+' '+x+' IDX\\n');
 const t=Date.now();while(!fs.existsSync('B/release')&&Date.now()-t<15000)Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,10);
 expect(x).toBe('1')}); //N'''.replace('IDX',str(idx)).replace('B/',str(b)+'/').replace('//N','//'+str(n))
 return text if n=='product' else '\n'.join(l for l in text.splitlines() if 'mkdirSync' not in l)
for mode in ['commit','add','rename','reset','product']:
 s=World(mode,{v:'1',A:T+"it('a',()=>{});",B:T+"it('b',()=>{});"},conf,{},label=sys.argv[1])
 try:
  for i,name in enumerate([A,B]):s.put(name,test(mode,i,s.b))
  s.g('add','.');s.g('commit','-qm','tests')
  if mode=='reset':s.put(v,'1');s.put('staged','staged');s.g('add','staged')
  t=time.time();s.start();trace=s.b/'trace'
  while (not trace.exists() or not trace.read_text().strip()) and time.time()-t<30:time.sleep(.02)
  line=trace.read_text().splitlines()[0];log('STARTED',mode,line);cwd=Path(line.split()[1]);assert cwd.is_relative_to(s.b/'there') and line.split()[2]=='1'
  alias=s.b/'synctree';alias.mkdir();(alias/'root').symlink_to(cwd,target_is_directory=True)
  if mode=='rename':s.g('mv',v,'data/other')
  else:
   s.put(v,'2');s.g('add',v)
   if mode=='commit':s.g('commit','-qm','two')
   if mode=='add':s.put(v,'3')
   if mode=='reset':s.g('reset','-q','HEAD','--',v,'staged')
  assert pack.stat().st_dev!=s.b.stat().st_dev
  sp.run([helper,s.trees[0],pack,s.home,s.home/'git',s.home/'ssh',alias],env=s.env,check=True,timeout=18)
  here=s.g('ls-files','-s');there=sp.check_output(['/usr/bin/git','ls-files','-s'],cwd=cwd,env=s.env,text=True).strip();assert here==there
  log('INDEX',mode,'identical', 'working file on machine still', ((cwd/v).read_text() if (cwd/v).exists() else 'gone'),'pack calls',[l for l in (s.b/'git.log').read_text().splitlines() if 'pack-objects' in l])
  (s.b/'release').touch();t=time.time();seen=[];last=None
  while time.time()-t<4:
   st=s.store()
   if last!=st:seen.append((round(time.time()-t,3),st));last=st
   if st=={A:'fail',B:'fail'}:break
   time.sleep(.025)
  log('GIT',mode,seen,'executions',trace.read_text().splitlines(), 'products',[l for l in (s.b/'git.log').read_text().splitlines() if 'literal)out/' in l][:5]);check(not any('pass' in x.values() for _,x in seen),mode+' no old pass');check(st=={A:'fail',B:'fail'},mode+' both red');log('CHECK',mode,s.named(A,B,wait=12000))
  if st!={A:'fail',B:'fail'}:
   log('STATUS',mode,s.sq('status','--full')[:3]);s.dump();log('GITCALLS',[l for l in (s.b/'git.log').read_text().splitlines() if 'out/' in l][:10])
 except Exception:traceback.print_exc();bad.append(mode)
 finally:(s.b/'release').touch();s.sq('stop')
end()
