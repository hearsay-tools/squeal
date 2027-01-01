from w import *
import w
writer=sys.argv[1];N=8
conf=dict(shared=dict(ref='refs/squeal',lookAgain=dict(everySeconds=2,forSeconds=20)),baseline=dict(onStart='lookup-only'),observe=dict(runtimeInputs=True),complexity=dict(enabled=False))
files={};names=[]
for i in range(N):
 a=f'test/t{i}.test.mjs';m=f'src/m{i}.mjs';names.append(a);files[m]='export const v=1;\n';files[a]=reads('m'+str(i)).replace('expect(v).toBe(1)',f'expect(v===1&&readFileSync(\'{m}\',\'utf8\').includes(\'v=1\')).toBe(true)')
def keys(s):return dict(s.q('select path,key from test_file_keys where worktree_id=?',s.id()))
def run(s):
 s.start();x=s.sq('run','--all','--wait','40000');log('RUN',s.label,x[0],x[1][-320:],x[2][-230:]);time.sleep(1);return s.store()
def stop(s):log('STOP',s.sq('stop')[:2])
def assertcli(s,*args):
 x=s.sq(*args);log('CLI',args[0],x[0],x[1][:260],x[2][:250]);assert x[0]==0
w.GIT=w.GIT.replace('case $mood in fail) exit 1;; esac','''case "$mood:$1" in fail:fetch) if mv "$b/once" "$b/fired" 2>/dev/null;then exit 128;fi;; esac''')
donor=World('donor',files,conf,label=writer);bare=donor.b/'origin.git';exp=donor.b/'export.json.gz';donor.g('clone','-q','--bare','.',bare);donor.g('remote','add','origin',bare);donor.g('fetch','-q','origin');donor.g('remote','set-head','origin','--auto')
try:
 orig=run(donor);dk=keys(donor);log('DONOR',orig,dk);assert len(orig)==N and set(orig.values())=={'pass'}
finally:stop(donor)
assertcli(donor,'export','--out',exp)
def prepare(s):
 s.g('remote','add','origin',bare);s.g('fetch','-q','origin');s.g('remote','set-head','origin','--auto');s.g('checkout','-q','-B','main','origin/main');s.put('src/m0.mjs','export const v=2;\n');s.put('src/m1.mjs','export const v=1; // edit\n');s.g('commit','-qam','changes')
# No results published yet, so the control is a cold run of the receiving engine.
cold=World('cold',files,conf);prepare(cold)
try:plain=run(cold);ck=keys(cold);log('COLD',plain,ck);assert plain=={n:'fail' if i==0 else 'pass' for i,n in enumerate(names)}
finally:stop(cold)
used=World('used',files,conf,label='stable');prepare(used);used.g('checkout','-q','-B','main','origin/main')
try:log('STABLE',run(used))
finally:stop(used)
used.put('src/m0.mjs','export const v=2;\n');used.put('src/m1.mjs','export const v=1; // edit\n');used.g('commit','-qam','changes');used.use('head');assertcli(donor,'ci','publish',exp)
for i in (0,1):
 s=used if i else World('fresh',files,conf)
 if not i:prepare(s)
 lane=dict(target='fake',runners=['vitest'],lanes='all',start='eager',planning='local',environmentMode='match-local',whenLost='not-run',diskCheck=dict(enabled=False));(s.home/'.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(s.trees[0]):lane})));s.machine('lost')
 if i:s.mood('fail');(s.b/'once').touch()
 try:
  s.start();ans=s.sq('status','--wait','10000','--json');log('FIRST',i,ans[0],json.loads(ans[1]).get('wait'),ans[2][:150]);time.sleep(10);x=s.store();seen=keys(s);calls=[l for l in (s.b/'git.log').read_text().splitlines() if 'fetch' in l or 'ls-remote' in l];log('TAKE',writer,i,x,'keysLikeCold',seen==ck,'matches',[n for n in names if ck.get(n)==dk.get(n)],'fetch',calls,'ran',s.runs());log('STATUS',s.sq('status')[:3]);log('NAMED',s.named(names[0],wait=1200),s.named(names[3],wait=1200))
  check(all(v not in ['pass','fail'] or plain.get(k)==v for k,v in x.items()),'no wrong result');check(all(ck.get(k)==seen.get(k) for k,v in x.items() if v in ['pass','fail']),'current keys');check(not i or (s.b/'fired').exists() and len([c for c in calls if 'fetch' in c])>=2,'retried');check({p for p,v in x.items() if v=='pass'}==set(names[2:]),'same content only')
 except Exception:traceback.print_exc();bad.append('exception');s.dump()
 finally:stop(s)
end()
