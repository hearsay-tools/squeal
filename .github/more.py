from w import *
import traceback, concurrent.futures as cf
case=sys.argv[1]
if case in ('local','away'):import subdir
# In just the child, refuse inotify_add_watch with the kernel's watch-limit error.
import ctypes
def deny():
 lib=ctypes.CDLL('libseccomp.so.2');lib.seccomp_init.restype=ctypes.c_void_p
 c=ctypes.c_void_p(lib.seccomp_init(0x7fff0000));assert c
 assert lib.seccomp_rule_add(c,0x5001c,lib.seccomp_syscall_resolve_name(b'inotify_add_watch'),0)==0
 assert lib.seccomp_load(c)==0
CONF=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False))
A='test/target.test.mjs'
paths={'dir':('out/list/new',"fs.readdirSync('out/list').includes('new')"),'file':('out/hidden/far/input',"fs.readFileSync('out/hidden/far/input','utf8')==='bad'"),'missing':('out/miss/new',"fs.existsSync('out/miss/new')"),'swap':('out/swap/under/bad',"fs.readdirSync('out/swap/under').includes('bad')")}
path,read=paths[case]
import w
w.GIT=w.GIT.replace('exec /usr/bin/git "$@"', '''
case "$*" in *check-ignore*)
 r="$PWD"; a="$b/${r##*/}"
 if test -f "$a.git" && mv "$a.git" "$a.fired"; then
   /usr/bin/git "$@"; code=$?
   f=$(cat "$a.fired"); t=$(date +%%s%%6N)
   case "$f" in out/swap/*) mv out/swap "$a.old" && mv "$a.next" out/swap;; *) printf bad > "$f";; esac
   echo git "$t" "$(date +%%s%%6N)" > "$a.time"
   exit $code
 fi;; esac
exec /usr/bin/git "$@"''')
for case in (['dir','swap'] if sys.argv[1]=='dir' else ['file','missing']):
 path,read=paths[case]
 for mode in ['one','two']:
  for phase in ['grow']:
   def trial(side):
    phase="more" if side=="head" else "grow"
    k=2 if mode in ['two','lim2'] else 1; lim=mode.startswith('lim'); tag=f'{case}-{mode}-{phase}-{side}';s=World(mode+phase,{'seed':'hi','src/m/keep':'ok'},CONF,trees=k,label=side+'-phase');out=[]
    try:
     for i,r in enumerate(s.trees):
      for p in ['out/list/seed','out/hidden/far/input','out/miss/seed','out/swap/under/seed']:s.put(p,'ok',i)
      nextdir=s.b/(r.name+'.next')/'under';nextdir.mkdir(parents=True);(nextdir/'bad').write_text('bad')
      s.put(A.replace('target','target'+str(i)),T+"import fs from 'node:fs';it('read',()=>{fs.readFileSync('out/hidden/far/input');let red="+read+";fs.appendFileSync('"+str(s.b/r.name)+".saw',Date.now()+' '+red+'\\n');if(!red)fs.writeFileSync('"+str(s.b/r.name)+'.'+phase+"','"+path+"');expect(red).toBe(false);});",i)
      s.put('untracked','force a check-ignore',i)
     def start(i):
      p=sp.run([s.bin,'start'],env=s.env,cwd=s.trees[i],text=True,capture_output=True,timeout=25,preexec_fn=deny if lim else None);log('START',tag,i,p.returncode,(p.stdout+p.stderr)[:200]);check(p.returncode==0 and ('max_user_watches' in p.stdout+p.stderr)==lim,tag+' watch '+str(i))
     start(0)
     if k==2:start(1)
     t=time.time();done={};seen=[[] for i in range(k)]
     while time.time()-t < 38:
      if time.time()-t>10 and not any(s.b.glob("*.time")):break
      for i,r in enumerate(s.trees):
       if i in done:continue
       p=s.b/(r.name+'.time');v=s.store(i).get(A.replace('target','target'+str(i)))
       if not seen[i] or seen[i][-1][1]!=v:seen[i].append((round(time.time()-t,3),v))
       if p.exists() and p.stat().st_size and v=='fail':done[i]=round(time.time()-int(p.read_text().split()[-1])/1e6,3)
      if len(done)==k:break
      time.sleep(.025)
     for i,r in enumerate(s.trees):
      def val(ext):
       p=s.b/(r.name+ext);return p.read_text().strip() if p.exists() else ''
      ran=val('.saw');stamp=val('.time');log('READ',tag,i,repr(ran),stamp,seen[i],done.get(i));out.append(done.get(i))
      if not check('false' in ran and 'true' in ran and i in done and stamp.startswith(phase),tag+' '+str(i)):log('POST',s.sq('status',w=i)[:3]);s.dump()
    except Exception:traceback.print_exc();bad.append(tag)
    finally:
     for i in reversed(range(k)):s.sq('stop',w=i)
    return out
   a,b=map(trial,['base','head'])
   log('PAIR',case,mode,phase,a,b,'delta',[round(y-x,3) for x,y in zip(a,b) if x and y])
 
end()

