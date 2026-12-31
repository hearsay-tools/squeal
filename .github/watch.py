from w import *
import traceback, concurrent.futures as cf
case=sys.argv[1]
# In just the child, refuse inotify_add_watch with the kernel's watch-limit error.
lib=PK/'limited.so'
sp.run(['cc','-shared','-fPIC','-o',lib,'-x','c','-'],input='#include <errno.h>\nint inotify_add_watch(int fd,const char *path,unsigned mask){errno=ENOSPC;return -1;}\n',text=True,check=True)
A='test/target.test.mjs'; B='test/timer.test.mjs'; I='i.fixture.mjs'
CONF=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False),runner=dict(hostIdleMinutes=30))
def trial(side,limited):
 cfg=CONF.copy(); tag=f'{case}-{limited}-{side}'; target=A; inputs={'src/a.mjs':'export const v=1;\n', 'data/value':'1'}
 if case=='ignored':
  inputs.update({'out/v':'1',I:"import test from 'node:test';import fs from 'node:fs';test('read',()=>{if(fs.readFileSync('out/v','utf8')!='1')throw Error('RED')});"});target=I;cfg['nodeTest']=[dict(name='extra',include=[I])]
 elif case=='new': inputs[A]=LIST
 elif case=='remove':inputs[A]=T+"it('file',()=>expect(readFileSync('data/value','utf8')).toBe('1'));"
 else:inputs[A]=reads('a')
 inputs[B]=T+"it('timer',()=>{});"
 s=World('observe'+case+str(limited),inputs,cfg,dict(planning='local' if case=='ignored' else 'remote',environmentMode='match-local' if case=='ignored' else 'remote-key'),label=side)
 if limited:s.env.update(LD_PRELOAD=str(lib))
 if case=='branch':
  s.g('checkout','-qb','red');s.put('src/a.mjs','export const v=2;\n');s.g('commit','-qam','red');s.g('checkout','-q','main')
 def change(red):
  if case=='ignored':s.put('out/v','2' if red else '1')
  if case=='edit':s.put('src/a.mjs','export const v='+('2' if red else '1')+';\n')
  if case=='new':
   if red:s.put('data/extra','x')
   else:(s.trees[0]/'data/extra').rename(s.b/'unused')
  if case=='remove':
   if red:(s.trees[0]/'data/value').rename(s.b/'removed')
   else:s.put('data/value','1')
  if case=='branch':s.g('switch','-q','red' if red else 'main')
 try:
  mark=s.b/'ends'; rel=s.b/'release';
  def gate(n):
   s.put(B,T+f"import fs from 'node:fs';it('timer',()=>{{fs.writeFileSync('{mark}',process.cwd());let t=Date.now();while(!fs.existsSync('{rel}')&&Date.now()-t<4200)Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,10)}}); //{n}")
  # The first red edit happens as the guest releases its last assertion. Do not query the daemon until after the SQLite measurement.
  result=s.start();check(('max_user_watches' in result[1]+result[2])==limited,tag+' watch condition')
  want={target:'pass',B:'pass'}
  if s.until(want,35)==None:raise ValueError(('no seed',s.store(),s.sq('status')[:3]))
  time.sleep(2);gate(1)
  if limited:sp.Popen([s.bin,'status','--wait','20000',B],env=s.env,cwd=s.trees[0],stdout=sp.DEVNULL,stderr=sp.DEVNULL)
  stop=time.monotonic()+35
  while not mark.exists() and time.monotonic()<stop:time.sleep(.02)
  check(mark.exists() and mark.read_text()!=str(s.trees[0]),tag+' remote end',mark.read_text() if mark.exists() else 'no gate')
  def measure(phase):
   t=time.time(); change(True)
   if phase=='end':rel.touch()
   prev='initial';seen=[]
   while time.time()-t < 68:
    st=s.store();v=st.get(target)
    if v!=prev:prev=v;seen.append((round(time.time()-t,3),v))
    if v=='fail' and st.get(B)=='pass':break
    time.sleep(.04)
   log('OBS',tag,phase,seen,'wait',round(time.time()-t,3),'looks',s.looks(t),'final',st)
   check(v=='fail',tag+' '+phase)
   if v!='fail':log('POST',tag,s.sq('status')[:3]);return False
   return True
  if not measure('end'):return
  change(False)
  # Explicitly restore a known quiet pass before observing the next natural tick.
  log('RESTORE',tag,s.named(target,wait=35000)); assert s.until(want,32)!=None
  time.sleep(3); start=time.time(); time.sleep(38)
  log('IDLE',tag,s.looks(start));measure('idle')
 except Exception:traceback.print_exc();bad.append(tag)
 finally:log('STOP',tag,s.sq('stop')[0])
for limited in (False,True):
 with cf.ThreadPoolExecutor(2) as p:list(p.map(lambda side:trial(side,limited),['head','base']))
end()
