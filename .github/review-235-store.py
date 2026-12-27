import sys,pathlib as P,time
sys.path.insert(0,str(P.Path.cwd()/'.github/review-235'))
from probe import Pair,emit,messages,data
f=Pair('base','jest');cells=0
try:
 f.boot()
 for step in range(4):
  for side in range(2):f.phase(side,step,step%2==1);cells+=1
 f.stop()
 for turn,tag in enumerate(['head','base']):
  f.switch(tag)
  for side in range(2):emit(type='saved_read',tag=tag,side=side,status=f.snapshot(side)[2]);f.edits(side,100+turn,False)
  f.boot()
  for side in range(2):
   ok,last,files,ms=f.wait(side,False,12);emit(type='changed_while_stopped',tag=tag,side=side,right=ok,files=files,plain=f.judge(side,f'offline-{turn}'),ms=ms);cells+=1
   f.phase(side,200+turn,True);cells+=1
   # Start setup failure from a proved all-pass source, so stale reuse cannot agree.
   f.write(side,'setup.cjs',"require('node:fs').readFileSync('setup-input.txt','utf8');throw new Error('review setup failure');\n");hooks=[f.hook(side)];ok,last,files,ms=f.wait(side,False,12)
   plain=f.judge(side,f'setup-bad-{turn}')
   for _ in range(3):hooks.append(f.hook(side));time.sleep(.06)
   emit(type='setup_transition',tag=tag,side=side,good=False,right=ok,files=files,plain=plain,ms=ms,messages=messages(hooks));cells+=1
   f.write(side,'setup.cjs',"require('node:fs').readFileSync('setup-input.txt','utf8');\n");hooks=[f.hook(side)];ok,last,files,ms=f.wait(side,True,12);plain=f.judge(side,f'setup-fixed-{turn}')
   for _ in range(3):hooks.append(f.hook(side));time.sleep(.06)
   emit(type='setup_transition',tag=tag,side=side,good=True,right=ok,files=files,plain=plain,ms=ms,messages=messages(hooks));cells+=1
  f.stop()
 emit(type='store_summary',executed=cells,expected=28,versions=['base','head','base'])
finally:f.stop();f.save('used-store-strong-setup')
