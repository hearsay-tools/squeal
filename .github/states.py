"""Item 2. One machine: refused -> repaired, lost -> back, lost -> back but refusing. head and base side by side.
The refusal is another install there, repaired by putting the same one there."""
from w import *
import concurrent.futures as cf, traceback
A='test/target.test.mjs'
def rows(s,p): return (s.b/p).read_text().splitlines() if (s.b/p).exists() else []
class Case:
    def __init__(c,label,mode,action):
        c.label,c.mode,c.action=label,mode,action
        s=c.s=World(f'st-{mode}-{action}',{'src/a.mjs':'export const v=1;\n',A:reads('a')},dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False),runner=dict(hostIdleMinutes=30)),dict(planning='remote',environmentMode='match-local'),label=label)
        s.start(); log('ST',label,mode,action,'seed',s.until({A:'pass'},40))
        time.sleep(3)
    def n(c): s=c.s; return sum(' status ' in f' {l} ' for l in rows(s,'git.log')),len(rows(s,'ssh.log'))
    def span(c,what,secs=0,do=None):
        a,t=c.n(),time.time(); r=do() if do else None; time.sleep(secs); b=c.n()
        log('ST',c.label,c.mode,c.action,what,'looks',b[0]-a[0],'ssh',b[1]-a[1],'at',[x[0] for x in c.s.looks(t)][:16],'store',c.s.store().get(A),(c.s.sq('status','--json')[1] and json.loads(c.s.sq('status','--json')[1]).get('remote') or '')[:150],r if r is None else str(r)[:260]); return b[0]-a[0]
    def cut(c,m):
        """The machine changes and its connection ends: the runner host there is killed."""
        s=c.s; s.machine(m); n=0
        for d in Path('/proc').iterdir():
            if d.name.isdigit():
                try: cmd=(d/'cmdline').read_bytes(); env=(d/'environ').read_bytes()
                except OSError: continue
                if b'runner-host' in cmd and b'HOME='+str(s.b/'there').encode() in env:
                    try: os.kill(int(d.name),signal.SIGKILL); n+=1
                    except OSError: pass
        s.put('src/a.mjs','export const v=1; // cut\n'); return n
    def play(c):
        s=c.s
        try:
            first={'refused':'refused','lost':'lost','lostrefuse':'lost'}[c.mode]
            c.span('cut',6,lambda:c.cut(first)); idle=c.span('idle 95 s',95)
            if c.label=='head': check(idle<=12,f'{c.mode} {c.action} idle looks',idle)
            if c.mode=='lostrefuse':
                s.machine('refused'); c.span('back but refusing: named wait',0,lambda:s.named(A,wait=9000)); idle=c.span('refusing idle 95 s',95)
                if c.label=='head': check(idle<=12,f'{c.mode} {c.action} refusing idle looks',idle)
            c.span('edit while away',4,lambda:s.put('src/a.mjs','export const v=1; // away\n'))
            c.span('retry while away',3,lambda:s.sq('retry',A)[:3]); c.span('wait while away',0,lambda:s.named(A,wait=5000)); c.span('wait again',0,lambda:s.named(A,wait=5000))
            s.machine('ok'); t=time.monotonic()
            if c.action=='edit': c.span('repaired: red edit',0,lambda:s.put('src/a.mjs','export const v=2;\n')); want='fail'
            elif c.action=='run': s.put('src/a.mjs','export const v=2;\n'); c.span('repaired: red edit and run',0,lambda:s.sq('run','tests','--wait','20000',A)[:2]); want='fail'
            else: s.put('src/a.mjs','export const v=2;\n'); c.span('repaired: red edit and waits',0,lambda:[s.named(A,wait=20000)[:2] for _ in range(2)]); want='fail'
            seen=set()
            while time.monotonic()-t<330 and s.store().get(A)!=want: seen.add(str(s.store().get(A))); time.sleep(.3)
            log('ST',c.label,c.mode,c.action,'RIGHT AFTER',round(time.monotonic()-t,1),s.store(),'meanwhile',seen); 
            check(s.store().get(A)==want and 'pass' not in seen,f'{c.label} {c.mode} {c.action} right, no pass before'); c.span('healthy idle 40 s',40)
        except Exception: traceback.print_exc(); bad.append('exception')
        finally: s.sq('stop')
jobs=[(l,m,a) for m in ('refused','lost','lostrefuse') for a in ('edit','run','wait') for l in ('head','base')]
with cf.ThreadPoolExecutor(6) as p: list(p.map(lambda j:Case(*j).play(),jobs))
end()
