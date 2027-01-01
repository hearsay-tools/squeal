from first import *
def two(ver,kind,machine=False,solo=False):
 x=Trial(ver,kind,machine,'down',8000)
 if not solo:
  put(x.a/'a.test.mjs',x.common+"import {it} from 'vitest';it('kept',()=>mark('kept'));" );x.commit()
 try:
  x.start();wait(lambda:x.find('down:init') and (solo or x.find('kept')));sleep(.5);at=ms();put(x.a/'b.test.mjs',x.body('edited',False,0));wait(lambda:x.find('body:edited'));wait(lambda:x.current(at));sleep(.2)
  log('NAMED',ver,kind,machine,solo,'delay',x.find('body:edited')[0]-at,'kept',len(x.find('kept')),'oldended',len(x.find('done:init')),'runs',x.runs(),'current',x.state(),'live',x.live());return True
 except Exception:traceback.print_exc();x.dump();return False
 finally:x.stop();sleep(.4);log('after stop live',x.live())
def mixed(ver):
 x=Trial(ver,'ordinary',False,'setup',8500,dict(nodeTest=[dict(name='beside',include=['long.mjs'])]));put(x.a/'long.mjs',x.common+"import test from 'node:test';test('long',async()=>{mark('long');await nap(11000);mark('longdone')})");x.commit()
 try:
  x.start();wait(lambda:x.find('long') and x.find('open'));sleep(.4);at=ms();put(x.a/'b.test.mjs',x.body('edited',False,0));wait(lambda:x.current(at) and len(x.state())==2,35);log('MIX',ver,x.events(),x.runs(),x.state());return len(x.find('long'))==len(x.find('longdone'))==1
 except Exception:traceback.print_exc();x.dump();return False
 finally:x.stop()
if __name__=='__main__':
 v=sys.argv[1];ok=two(v,'named')
 if v=='head':ok &= two(v,'named',True);ok &= mixed(v)
 if v=='base':ok &= two('stable','named')
 for k in ['slow','low']:
  ok &= two(v,k,solo=True);ok &= two(v,k)
  if v=='base':ok &= two('stable',k,solo=True);ok &= two('stable',k)
 assert ok
