from w import *
import traceback,collections
mode=sys.argv[1];remote='away' in mode;take='take' in mode
cfg=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False))
names=['flat','recursive','link'];files={f'test/{name}.test.mjs':name for name in names}
def trial(side):
 s=World(mode+side,{'data/a/item':'ok','links/a/item':'ok'},cfg,label='stable');r=s.trees[0];(r/'links/alias').symlink_to('a/item')
 def observed():return s.q("select key,substr(value,1,160) from meta where key glob 'observed.*' or key glob 'dev.inventory.recursive.*'")
 def ran():return {n:(s.b/n).read_text().splitlines() if (s.b/n).exists() else [] for n in names}
 def wait(step,want,seconds=32):
  t=s.until({k:want for k in files if 'link' not in k},seconds);time.sleep(1.1);trace=ran();log('RESULT',side,step,want,t,s.store(),trace)
  if not check(t!=None and all(s.store().get(k)==want for k in files if 'link' not in k),side+' '+step):log('STATUS',s.sq('status')[:3]);s.dump();raise RuntimeError('did not settle')
  return trace
 for path,n in files.items():
  d='links' if n=='link' else 'data';ls="fs.readdirSync('"+d+"',{recursive:true})" if n!='flat' else "fs.readdirSync('data/a')"
  js=T+"import fs from 'node:fs';it('"+n+"',()=>{let entries="+ls+";let red=(fs.readFileSync('"+d+"/a/item','utf8')==='bad')!==entries.some(n=>n.endsWith('newfile'));red=red!==entries.some(n=>n.endsWith('newfolder'));"
  if remote and side=='head':js+="if(process.cwd().includes('/there/')){let p='out/check-'+Date.now()+'-'+process.pid;fs.mkdirSync(p,{recursive:true});fs.writeFileSync(p+'/value','x');expect(fs.readFileSync(p+'/value','utf8')).toBe('x');}"
  js+="fs.appendFileSync('"+str(s.b/n)+"',(process.cwd().includes('/there/')?'away':'here')+'-'+red+'\\n');expect(red).toBe(false);});";s.put(path,js)
 s.g('add','test','links/alias');s.g('commit','-qm','tests')
 try:
  s.start();before=wait('stable','pass',60);log('OBSERVED',side,observed());dest=s.b/'seed.gz'
  if not take:
   reply=s.sq('export','--out',dest);log('EXPORT',reply[:3]);assert reply[0]==0
  assert s.sq('stop')[0]==0
  if not take:s.state.rename(s.b/'old')
  if remote:
   lane=dict(target='fake',runners=['vitest'],lanes='all',start='eager',planning='local',environmentMode='match-local',whenLost='not-run',diskCheck=dict(enabled=False));(s.home/'.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(r):lane})))
  s.use(side)
  if not take:
   reply=s.sq('import',dest);log('IMPORT',reply[:3]);assert reply[0]==0
  s.start();after=wait('startup','pass');log('REUSE',side,{n:len(after[n])-len(before[n]) for n in names},observed());
  # A first fresh run after a comment edit: one per test, unless the link requires another proof.
  for path in files:s.put(path,(r/path).read_text()+'\n// after transfer\n')
  time.sleep(2);prev=wait('first','pass');log('FIRST',side,{n:len(prev[n])-len(after[n]) for n in names},observed())
  for step,want in [('edit','fail'),('newfile','pass'),('newfolder','fail')]:
   for d in ['data','links']:
    if step=='edit':s.put(d+'/a/item','bad')
    elif step=='newfile':s.put(d+'/a/newfile','x')
    else:s.put(d+'/a/newfolder/child','x')
   now=wait(step,want);check(all(len(now[n])>len(prev[n]) for n in names),side+' '+step+' ran');prev=now
  if remote:log('MACHINE',side,(s.b/'ssh.log').read_text()[-140:]);check(all(any('away-' in a for a in prev[n]) for n in names),side+' away')
 except Exception:traceback.print_exc();bad.append('exception '+side)
 finally:log('STOP',s.sq('stop')[:2])
for side in ('head','base'):trial(side)
end()

