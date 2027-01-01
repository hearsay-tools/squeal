from review import *
def fault(task):
 i,verb,mode,phase=task
 try:
  s=Case(i,'head');r=s.root;d=s.d
  try:
   # Wait on a marker outside the worktree on the first run after the change.
   gated=body.replace("it('inputs',()=>{", "import fs from 'node:fs';it('inputs',async()=>{if(fs.existsSync('../hold')){fs.writeFileSync('../entered','');while(fs.existsSync('../hold'))await new Promise(r=>setTimeout(r,5))}")
   s.put('a.test.mjs',gated);s.git('add','a.test.mjs');s.git('commit','-qm','gate');s.start();assert s.wait()[1]=='pass'
   (d/'trace').write_text(''); lock=s.git('rev-parse','--git-path','index.lock').strip().decode()
   if phase=='end':
    (d/'hold').touch();s.put('a.test.mjs',gated+'\n// trigger');s.signal('entered')
   cmd={'fail':"echo 'fatal: intermittent' >&2; exit 128",'slow':'sleep 5','lock':f'''set -C; : > "{lock}" || exit 73; /usr/bin/git "$@"; res=$?; mv "{lock}" "$D/unlocked";exit $res''','warn':'''/usr/bin/git "$@"; sleep .2; echo "warning: could not open directory 'gone/': No such file or directory" >&2; exit 0'''}[mode]
   s.arm_git(verb,': > "$D/fire"; '+cmd)
   start=time.monotonic()
   if phase=='end':
    if verb=='ls-files':s.put('novel','yes')
    (d/'hold').rename(d/'past')
   else:s.put('data/new.flag','BAD')
   s.signal('fire');s.put('data/last.flag','BAD');t=time.time()*1000
   a=s.wait();calls=(d/'trace').read_text().splitlines();saved=[o for p,k,o,when in s.dbread()[2] if when>=t]
   s.put('data/last.flag','yes');s.put('data/new.flag','yes');b=s.wait()
   return dict(i=i,verb=verb,mode=mode,phase=phase,first=a,next=b,dur=round(time.monotonic()-start,1),calls=collections.Counter(c.split()[0] for c in calls),saved=saved,unlocked=(d/'unlocked').exists())
  finally:s.stop()
 except Exception:return dict(i=i,verb=verb,mode=mode,phase=phase,fault=traceback.format_exc()[-800:])
seq=[(v,m,p) for p in ['begin','end'] for v in ['status','ls-files','config','rev-parse'] for m in ['fail','slow','lock'] for _ in range(3)]+[('ls-files','warn',p) for p in ['begin','end'] for _ in range(2)]
with cf.ThreadPoolExecutor(3) as pool:
 for x in pool.map(fault,[(i,*a) for i,a in enumerate(seq)]):print('FAULT',json.dumps(x),flush=True)
