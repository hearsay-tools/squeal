import os,subprocess as sp,shutil,time,traceback,json,tempfile,concurrent.futures as cf
from pathlib import Path as P
T=P(os.environ['TMPDIR']); rows=T/'rows'; rows.mkdir(); W=P.cwd(); git=shutil.which('git'); node=shutil.which('node')
cmds=['status','why a','checks','failures','code','status a.test.mjs','status --wait 1600','run --fast --wait 1600']
cmds+=[s+' --json' for s in cmds]+['run tests --base HEAD --wait 1600 --json']
# The last case is the supported JSON form of run. Probe unsupported flags too.
def validate(rs):
 return [(r['cmd'],r['rc']) for r in rs if r['cmd'] in cmds and r['cmd'] not in (cmds[10],cmds[15]) and (r['rc']==0 or ', current' in r['out'] or '"validity": "current"' in r['out'])]
def exercise(spec):
 side,watch,kind=spec; label=f'{side}-{watch}-{kind}'
 h=P(tempfile.mkdtemp(dir=T)); root=h/'r'; root.mkdir(); b=h/'bin'; b.mkdir(); g=b/'git'; log=h/'gitlog'; mode=h/'mode'; records=[]; data=rows/(label+'.jsonl'); start=time.monotonic()
 def now():return round(time.monotonic()-start,3)
 def gitlog():return log.read_text().splitlines() if log.exists() else []
 def pids():
  out=[]
  for p in P('/proc').glob('[0-9]*'):
   try:
    if os.path.realpath(p/'exe')==str(T/side/'squeal') and str(h) in (p/'environ').read_bytes().decode(errors='replace'):out.append(p.name)
   except OSError:pass
  return out
 def put(path,text):
  f=h/'new'; f.write_text(text); f.replace(path)
 def edit(n,fail):
  token='throw Error("edit'+str(n)+'")' if fail else ''
  put(root/'a.test.mjs',"import t from 'node:test';t('a',()=>{"+token+"}); // "+str(n)+'\n')
 def op(phase,s,program=side):
  a=now(); calls=len(gitlog()); argv=[str(T/program/'squeal')]+s.split()
  if s=='start' and watch=='limited':argv=[str(T/'restrict')]+argv
  try:
   x=sp.run(argv,cwd=root,env=env,capture_output=True,text=True,timeout=24)
   res=dict(rc=x.returncode,out=x.stdout,err=x.stderr)
  except sp.TimeoutExpired:res=dict(rc=99,out='',err='TIMEOUT')
  rec=dict(phase=phase,cmd=s,beg=a,end=now(),before=calls,after=len(gitlog()),**res)
  with data.open('a') as f:f.write(json.dumps(rec)+'\n')
  records.append(rec);return rec
 def roundtrip(phase,parallel=False):
  if parallel:
   with cf.ThreadPoolExecutor(12) as ex: rs=list(ex.map(lambda s:op(phase,s),cmds))
  else:rs=[op(phase,s) for s in cmds]
  print(label,phase,','.join(str(r['rc']) for r in rs),'calls',len(gitlog()),'sec',now())
  return rs
 def settle(phase,program=side):
  r=op(phase,'status --wait 15000 a.test.mjs',program);print(label,phase,r['rc'],r['out'][:100].replace('\n',' '),r['err'][:90]);return r
 def ctrl(on):
  if kind=='missing':
   if on:g.rename(h/'off')
   else:(h/'off').rename(g)
  elif kind=='lock':
   if on:(root/'.git/index.lock').touch()
   else:(root/'.git/index.lock').rename(h/'oldlock')
  else:put(mode, (kind if kind!='mixed' else 'exit')+'\n' if on else 'ok\n')
 env=dict(PATH=str(b)+':'+os.environ['PATH'],HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),GIT_NO_REPLACE_OBJECTS='1')
 if kind=='missing':
  (b/'node').symlink_to(node);env['PATH']=str(b)
 g.write_text(f'''#!/bin/sh
read m < '{mode}'
echo "$(/bin/date +%s.%N) $m $*" >> '{log}'
case $m in
 once) if /bin/mkdir '{h}/once' 2>/dev/null; then exit 1; fi;;
 exit) exit 1;;
 hang) exec /bin/sleep 19;;
 dubious) export GIT_TEST_ASSUME_DIFFERENT_OWNER=1;;
esac
exec '{git}' "$@"
''');g.chmod(0o755);mode.write_text('ok\n')
 try:
  put(root/'.gitignore','node_modules/\n'); cfg={'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'}}
  if kind in ['mixed','broken','vitest']:
   if kind=='vitest':del cfg['nodeTest']
   put(root/'vitest.config.mjs',"throw Error('test configuration failed review1267');\n")
   put(root/'v.spec.mjs',"import {it} from 'vitest';it('v',()=>{});")
   (root/'node_modules').mkdir()
   for dep in ['vitest','@vitest']:
    src=W/'node_modules'/dep
    if src.exists():(root/'node_modules'/dep).symlink_to(src.resolve())
  put(root/'squeal.config.json',json.dumps(cfg))
  if kind!='empty':edit(0,False)
  if kind!='norepo':
   for args in ['init -q','add .','-c user.name=T -c user.email=t@example.org commit -qm x']:
    sp.run([git]+args.split(),cwd=root,env=env,check=True)
  if kind in ['norepo','fresh']:
   roundtrip('cold');return
  if kind=='oldstore':
   op('seed','start','TAG');settle('seed-wait','TAG');op('seed-end','stop','TAG');time.sleep(1)
   roundtrip('read-old')
  r=op('start','start');print(label,'started',r['rc'],'limited?', 'max_user_instances' in r['out']+r['err'],r['err'][:150]);
  if kind in ['empty','vitest']:
   time.sleep(2);roundtrip('control');return
  edit(1,False);settle('before');roundtrip('healthy');pid0=pids()
  if kind in ['oldstore','broken']:
   edit(2,True);settle('new-fail');roundtrip('failing');edit(3,False);settle('fixed');roundtrip('fixed-read');return
  ctrl(True);edit(2,True)
  if watch=='native':time.sleep(.52)
  first=roundtrip('first',True)
  if kind!='once':
   time.sleep(11.5 if kind=='hang' else 2.4)
   edit(3,True);time.sleep(.52)
   second=roundtrip('repeat',kind=='hang')
   if kind in ('exit','mixed','hang','dubious','missing'):
    third=roundtrip('again',kind=='hang')
    if side=='CAN' and kind=='exit' and watch=='limited':
     planted=[dict(r,rc=0) if r['cmd']=='failures' else r for r in third]
     print('ORACLE intact',validate(third),'planted',validate(planted))
  ctrl(False);pid1=pids();settle('heal');roundtrip('healed');edit(4,False);settle('after');roundtrip('restored');pid2=pids()
  print(label,'pids',pid0,pid1,pid2)
  (rows/(label+'.pids')).write_text(json.dumps([pid0,pid1,pid2]))
 except Exception:
  print('EXCEPTION',label);traceback.print_exc()
 finally:
  if kind!='norepo':op('end','stop')
  (rows/(label+'.gitlog')).write_text('\n'.join(gitlog()))
scenarios=[(s,w,k) for k in ('hang','mixed','exit','missing','dubious','lock','once') for w in ('native','limited') for s in ('OLD','CAN')]
scenarios += [(s,'native',k) for k in ('norepo','fresh','broken','empty','vitest','oldstore') for s in ('OLD','CAN')]
with cf.ThreadPoolExecutor(4) as pool:list(pool.map(exercise,scenarios))
