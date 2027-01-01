from review import *
class Complex(Case):
 def __init__(s,i,arm):
  super().__init__(i,arm);s.kind=['rebase','merge','submodule','restart','overflow'][i//5];git=s.git
  if s.kind in ['merge','rebase']:
   old=git('branch','--show-current').strip().decode();git('switch','-qc','up');s.put('else/file','side');git('commit','-qam','side');git('switch','-q',old);s.put('else/file' if s.kind=='merge' else 'second','ours');git('add','else/file' if s.kind=='merge' else 'second');git('commit','-qm','ours')
  if s.kind=='submodule':
   source=s.d/'origin';git('clone','-q','.',str(source));git('-c','protocol.file.allow=always','submodule','add','-q',str(source),'vendor');git('commit','-qm','add module')
 def act(s):
  s.plan=[s.kind,'new red input'];git=s.git
  if s.kind=='merge':
   try:git('merge','--no-edit','up');raise Exception('no conflict')
   except sp.CalledProcessError as e:assert e.returncode==1 and b'else/file' in git('ls-files','-u')
  if s.kind=='rebase':git('rebase','up')
  if s.kind=='submodule':s.put('vendor/data/inner.flag','yes')
  if s.kind=='restart':s.change('tick');s.stop()
  if s.kind=='overflow':
   s.arm_git('status','''/usr/bin/git "$@" > "$D/snap" || exit 128
: > "$D/started"
for n in $(seq 1 800);do test ! -f "$D/release" || break; sleep .01;done
cat "$D/snap";exit 0''');s.change('tick');s.signal('started')
   for n in range(22000):s.put('a-noise' if n%2==0 else 'b-noise',str(n))
  s.put('data/new.flag','BAD')
  if s.kind=='overflow':(s.d/'release').touch()
  if s.kind=='restart':s.start()
for i in [0,1,5,6,10,11,15,16,20,21]:
 for arm in ['head','base']:
  try:
   case=Complex(i,arm)
   try:print('EXTRA '+json.dumps(case.test()))
   finally:case.stop()
  except Exception:print('ERR',i,arm,traceback.format_exc()[-1200:])
