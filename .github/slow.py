from w import *
import traceback, concurrent.futures as cf
how=sys.argv[1];A='test/target.test.mjs';B='test/broken.test.mjs'
config=dict(checks=[dict(name='suite',runner='vitest',at='manual')],complexity=dict(enabled=False))
files={A:CFG+"import {v} from '../src/value.mjs';it('data',()=>{expect(v).toBe(1);expect(readdirSync('data').length).toBe(1)});",'src/value.mjs':'export const v=1;','data/old':'1',B:T+"it('otherfailure',()=>{throw Error('OLD-FAILURE')});"}
def trial(side):
 s=World(how,files,config,label=side);tag=how+'-'+side;gate=s.b/'held'
 script=s.home/'git';script.write_text(script.read_text().replace('case $mood in fail) exit 1;; esac','''case " $* " in *" status "*)
 if [ "$mood" != ok ]; then
   if mkdir "$b/held" 2>/dev/null; then date +%s.%N > "$b/began"; fi
   python3 -c 'import sys,time;time.sleep(max(0,float(sys.argv[1])+20-time.time()))' "$(cat "$b/began")"
   if [ ! -e "$b/end" ]; then date +%s.%N > "$b/end"; fi
   if [ "$mood" = bad ]; then echo testfail >&2; exit 128; fi
 fi;; esac'''))
 def ask(args):
  c,o,e,d=s.sq(*args.split());text=' '.join(o.split());
  if '--json' in args:
   text=' '.join(l.strip() for l in o.splitlines() if any(k in l for k in ['reason','result','current','validity','unsynced','verdict','code','state','stale','outcome']))
  log('SAMPLE',tag,phase,args,c,round(d,2),text[:1050],e[:180].strip());return o
 def batch():
  # Keep the query count below the limit for most of this period.
  cmds=['status','why cfg','failures','status --json','status '+A,'why cfg --json','failures --json','status --json '+A]
  with cf.ThreadPoolExecutor(3) as pool:return dict(zip(cmds,pool.map(ask,cmds)))
 try:
  s.start();time.sleep(2);log('SEED',tag,s.sq('run','suite','--wait','30000')[:3]);assert s.until({A:'pass',B:'fail'},12)!=None
  phase='seed';ask('why cfg');ask('status '+A);time.sleep(1)
  s.mood('bad' if how=='fail' else 'slow');s.put('src/value.mjs','export const v=2;');s.put('trigger/entry','1')
  deadline=time.time()+9
  while not gate.exists() and time.time()<deadline:time.sleep(.02)
  assert gate.exists();t=time.time();s.g('config','test.key','not-for-output');s.put('data/new','additional');s.g('add','data/new')
  for n in [2,10,16]:
   time.sleep(max(0,t+n-time.time()));phase='busy'+str(n);out=batch()
   if side=='head':
    for key in ['status','why cfg','failures']:check('comparison with the files is pending' in out[key] and ', current' not in out[key],tag+' '+phase+' '+key)

  time.sleep(max(0,t+22-time.time()));log('DURATION',tag,float((s.b/'end').read_text())-t if (s.b/'end').exists() else 'no retry',s.looks(t-.1)[:15]);phase='ended';batch();s.mood('ok')
  if how=='fail':s.put('src/value.mjs','export const v=3;')
  time.sleep(3);phase='clear';out=batch()
  if side=='head':
   check('comparison with the files is pending' not in out['status'],tag+' pending cleared');check('Git config file' in out['status '+A] and 'src/value.mjs' in out['status '+A] and 'not-for-output' not in out['status '+A],tag+' reasons')
  log('AFTER',tag,s.sq('run','suite','--wait','25000')[:2],s.store());check(s.until({A:'fail',B:'fail'},5)!=None,tag+' fail')
 except Exception:traceback.print_exc();bad.append(tag)
 finally:s.mood('ok');s.sq('stop')
with cf.ThreadPoolExecutor(2) as p:list(p.map(trial,['head','base']))
end()
