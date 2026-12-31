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
   # The group resolves HEAD in the CLI. Keep this caller working even if
   # Git in the daemon fails, to test the actual JSON selection and wait.
   cli=dict(env,PATH=os.environ['PATH']) if '--base' in s else env
   x=sp.run(argv,cwd=root,env=cli,capture_output=True,text=True,timeout=24)
   res=dict(rc=x.returncode,out=x.stdout,err=x.stderr)
  except sp.TimeoutExpired:res=dict(rc=99,out='',err='TIMEOUT')
  rec=dict(phase=phase,cmd=s,beg=a,end=now(),before=calls,after=len(gitlog()),**res)
  with data.open('a') as f:f.write(json.dumps(rec)+'\n')
  records.append(rec);return rec
 def roundtrip(phase,parallel=False):
  if kind=='fresh':
   rs=[op(phase,s) for s in cmds if not s.startswith('run ')]+[op(phase,s) for s in cmds if s.startswith('run ')]
  elif parallel:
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
 slow*) if [ "$1" = status ] && [ "$2" = --porcelain=v2 ]; then
   d=${{m#slow}}; d=${{d%-*}}
   if [ "$m" = "slow$d-all" ] || /bin/mkdir '{h}/'$m 2>/dev/null; then
     /bin/sleep "$d"
     '{git}' "$@"; rc=$?
     echo "$(/bin/date +%s.%N) $m done $rc" >> '{log}'
     exit "$rc"
   fi
   fi;;
 exit) exit 1;;
 hang) exec /bin/sleep 19;;
 dubious) echo "fatal: detected dubious ownership in repository '$PWD'" >&2; exit 128;;
 changing) echo "transient Git error $$" >&2; exit 1;;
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
  if kind in ('slow1.5','slow3','large','busy','shortlock'):
   t=root/'a.test.mjs'
   if kind=='large':
    # One large Git listing, with no change to the test. Stage as one tree.
    many=h/'many';many.mkdir()
    for i in range(24000):(many/f'{i}.txt').write_text('ok')
   for ms in (1000,1600,5000):
    if kind.startswith('slow'):
     put(mode,kind+'-'+str(ms)+'\n');put(t,t.read_text())
    if kind=='large':
     if ms==1600:(root/'files').rename(many)
     else:many.rename(root/'files')
    if kind=='busy':
     put(t,"import t from 'node:test';t('a',()=>{let e=Date.now()+2400;while(Date.now()<e){};}); // "+str(ms)+'\n')
    if kind=='shortlock':
     (root/'.git/index.lock').touch();edit(ms,ms==1600)
     time.sleep(.5);(root/'.git/index.lock').rename(h/('lock-'+str(ms)))
    else: time.sleep(.22)
    phase='good'+str(ms)
    out=op(phase,'status --wait '+str(ms)+' --json')
    print('GOOD',label,ms,out['rc'],out['before'],out['after'],out['out'][-175:].replace('\n',' '))
    put(mode,'ok\n');settle('settle'+str(ms));op('next'+str(ms),'status --json')
   if kind.startswith('slow'):
    # Sustained latency, no edited test and no failed Git subprocess.
    put(mode,kind+'-all\n')
    for ms in (1000,1600,5000):
     put(t,t.read_text());time.sleep(.22);op('sustain'+str(ms),'status --wait '+str(ms))
    put(mode,'ok\n');settle('final')
   print('PIDS',label,pid0,pids());return
  ctrl(True);edit(2,True)
  if watch=='native':time.sleep(.52)
  if kind=='lock':
   # A lock need not make a read-only command fail. Verify the edits first.
   settle('locked')
  if kind=='hang' and watch=='native':
   with cf.ThreadPoolExecutor(5) as w:
    pending=[w.submit(op,'hung-wait','status --wait '+str(ms)+' --json') for ms in (1000,1600,5000)]
    first=roundtrip('first',True)
    op('inflight','status --json');op('inflight','why a');op('inflight','failures')
    for fut in pending:fut.result()
   op('past-limit','status --wait 1600 --json');op('past-limit','status --json')
  else:first=roundtrip('first',kind!='lock')
  if kind!='once':
   time.sleep(11.5 if kind=='hang' else 2.4)
   edit(3,True);time.sleep(.52)
   # Capture a single wait as well as a busy window around the deadline.
   if kind in ('hang','exit','mixed','missing','dubious','changing'):
    op('solo-wait','status --wait 1200 --json')
   second=roundtrip('repeat',kind=='hang')
   if kind in ('exit','mixed','hang','dubious','missing','changing'):
    third=roundtrip('again',True)
    if side=='CAN' and kind=='exit' and watch=='limited':
     planted=[dict(r,rc=0) if r['cmd']=='failures' else r for r in third]
     print('ORACLE intact',validate(third),'planted',validate(planted))
  ctrl(False);pid1=pids();op('first-healed','status');settle('heal');roundtrip('healed');edit(4,False);settle('after');roundtrip('restored');pid2=pids()
  print(label,'pids',pid0,pid1,pid2)
  (rows/(label+'.pids')).write_text(json.dumps([pid0,pid1,pid2]))
 except Exception:
  print('EXCEPTION',label);traceback.print_exc()
 finally:
  if kind!='norepo':op('end','stop')
  (rows/(label+'.gitlog')).write_text('\n'.join(gitlog()))
scenarios=[(s,w,k) for k in ('hang','mixed','exit','missing','dubious','lock','once','changing') for w in ('native','limited') for s in ('OLD','CAN')]
scenarios += [(s,w,k) for k in ('norepo','fresh','broken','empty','vitest','oldstore') for w in (['native','limited'] if k in ['broken','vitest'] else ['native']) for s in ('OLD','CAN')]
extra=[(s,'native',k) for k in ('slow1.5','slow3','large','busy','shortlock') for s in ('OLD','CAN')]
with cf.ThreadPoolExecutor(2) as pool:list(pool.map(exercise,extra))
with cf.ThreadPoolExecutor(4) as pool:list(pool.map(exercise,scenarios))
