from w import *
import concurrent.futures as cf,traceback
A='test/target.test.mjs'; B='remote.fixture.mjs'; N=shutil.which('node')
wake='echo wake >> "$HOME/wakes"; echo \'{"v":1,"id":"box","destination":"fake","sleepOnIdle":true}\''
pool=dict(target=None,provider='command',start='on-demand',runners=['node-test'],environmentMode=None,providerConfig=dict(acquire=['/bin/sh','-c',wake],wake=['/bin/sh','-c',wake],sleep=['/bin/sh','-c','echo sleep >> "$HOME/slept"']))
config=dict(nodeTest=[dict(name='app',include=['**/*.fixture.mjs'])],baseline=dict(onStart='lookup-only'),runner=dict(hostIdleMinutes=1),complexity=dict(enabled=False),stop=dict(waitMs=0))
files={A:reads('a')+"it('listed',()=>expect(readdirSync('out').length).toBe(1));it('runtime',()=>expect(process.versions.node.split('.')[0]).toBe('26'));",B:"import test from 'node:test';test('there',()=>{});",'src/a.mjs':'export const v=1;','out/one':''}
def turn(mode):
 s=World('rest'+mode,files,config,pool);node=s.home/'node';node.symlink_to(N)
 def setnode(path): (s.home/'next').symlink_to(path); (s.home/'next').replace(node)
 def change():
  if mode=='node':setnode(os.environ['N22'])
  elif mode=='file':s.put('src/a.mjs','export const v=2;')
  elif mode=='folder':s.put('out/two','')
 def undo():
  if mode=='node':setnode(N)
  elif mode=='file':s.put('src/a.mjs',files['src/a.mjs'])
  elif mode=='folder':(s.trees[0]/'out/two').rename(s.home/'saved')
 def wakes():return (s.home/'wakes').read_text().count('wake') if (s.home/'wakes').exists() else 0
 def ask(part,path=A,wait=None):
  c,st,m=s.named(path,wait=wait);log('REST',mode,part,path,wait,c,st,m,'wakes',wakes());return c
 def confirm(part):
  for wait in (None,14000):
   c=ask(part,A,wait)
   if mode!='same':check(c!=0,mode+' no old pass '+part)
  log('STATUS',mode,part,s.sq('status')[1][:650]);
 try:
  s.start();assert ask('seed',B,22000)==0 and ask('seed',A,22000)==0;time.sleep(2);p=s.sq('pools','sleep');log('SLEEP',mode,p[:3]);assert p[0]==0 and (s.home/'slept').exists()
  n=wakes();time.sleep(66)
  for path in [A,B]:
   for wait in (None,8000):check(ask('unchanged',path,wait)==0,mode+' unchanged')
  check(wakes()==n,mode+' no wake',n,wakes());change();confirm('asleep')
  s.sq('stop');undo();s.start();ask('restored',A,20000);ask('restored',B,20000);time.sleep(2);s.sq('stop');change();n=wakes();s.start();confirm('restart');log('RESTART',mode,n,wakes(),s.store());
 except Exception:traceback.print_exc();s.dump();raise
 finally:s.sq('stop')
with cf.ThreadPoolExecutor(4) as pool_:list(pool_.map(turn,['same','node','file','folder']))
end()
