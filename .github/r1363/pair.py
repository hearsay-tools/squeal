from seed import *
def pair(ver):
 x=Trial(ver);b=peer(x);log('PAIR',ver)
 try:
  if ver=='stable':x.env.pop('SQUEAL_RUNNER_HOST')
  x.warm();rc,msg=x.cli('start',root=b);assert not rc,msg
  put(b/'b.test.mjs',x.body('before-peer'));wait(lambda:x.find('body:before-peer') and x.state(b) and x.state(b)[0][1]=='pass',25);sleep(.6)
  log('warm peer',x.state(b),x.summary(),x.wire().count('open'));assert x.wire().count('open')==2
  n=len(x.find('install'));x.slow('install');wait(lambda:len(x.find('install'))>n,12);start=x.find('install')[-1];sleep(6)
  t=ms();put(b/'b.test.mjs',x.body('peer',True));wait(lambda:x.find('body:peer') and x.state(b) and x.state(b)[0][1:5]==('fail','current',None,'fail'),80);elapsed=ms()-t
  wait(lambda:x.find('done')[-1]>start,55);sleep(.6);log('PAIR-RESULT',ver,'delay',elapsed,'ms','started',x.find('body:peer')[0]-t,'install',x.find('done')[-1]-start,'installs',len(x.find('install'))-n,'opens',x.wire().count('open'),'states',x.state(),x.state(b),'transitions',x.transitions(),'summary',x.summary());assert fresh(x,b)=='fail'
 except Exception:traceback.print_exc();x.dump();log(x.wire()[-50:]);raise
 finally:
  x.stop();sleep(.8);log('peer left',x.processes())
if __name__=='__main__':pair(sys.argv[1])
