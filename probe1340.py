import os,sys,subprocess as sp,shutil,time,itertools,json,traceback,sqlite3,contextlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
T=Path(os.environ['TMPDIR'])
which=os.environ['WHICH']
node=Path(shutil.which('node')); alternate=Path(os.environ['OTHER'])
bundle='plugins/claude-code/dist/cli/squeal.mjs'
cli=[node,'--disable-warning=ExperimentalWarning',T/bundle] if which=='stable' else [T/'target/debug/squeal']
print('Version',which,sp.check_output([*cli,'--version'],text=True).strip(),node,alternate)
# Same ssh stand-in as the remote tests: distinct home, real runner and tracked tree.
SSH=r'''#!/bin/sh
set -eu
base=${0%/*}
HOME=$base/there; export HOME; cd "$HOME"
kind=$(cat "$base/kind")
echo "$kind" >> "$base/contacts"
case "$kind" in
  lost) echo 'unreachable' >&2; exit 255;;
  refuse) export PROBE_COLOR=red;;
  node) export PATH="OTHER_DIR:$PATH";;
esac
for cmd; do :; done
case "$cmd" in *' runner-host '*)
  tree=$(printf '%s' "$cmd" | tr -d "'" | sed -n 's/.* runner-host \([^ ]*\) .*/\1/p')
  mkdir -p "$tree/node_modules"
  cp -r "$base/$kind/node_modules/." "$tree/node_modules/"
  echo "$tree" >> "$base/trees"
  echo "$$" > "$base/guestpid";;
esac
exec sh -c "$cmd"
'''.replace('OTHER_DIR',str(alternate.parent))
FILE='probe.test.mjs'
LOG=T/'observed'
TEST='''import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import answer from 'demo';
test('matches',()=>{
 const fact=[process.version,answer,process.env.PROBE_COLOR || 'blue'];
 fs.appendFileSync('MARK'+process.cwd().split('/t/').pop().split('/')[0],JSON.stringify([process.cwd(),...fact])+'\\n');
 assert.deepEqual(fact,['v26.13.0',1,'blue']);
});
'''.replace('MARK',str(LOG))
K=['answers','refuse','lost','node','changed','lock']
def install(root,k):
    p=root/'node_modules/demo'; p.mkdir(parents=True,exist_ok=True)
    v='2.0.0' if k=='lock' else '1.0.0'
    (p/'package.json').write_text(json.dumps(dict(name='demo',version=v,main='index.js')))
    (p/'index.js').write_text('module.exports = %d;\n' % (2 if k in ['changed','lock'] else 1))
    (p.parent/'.package-lock.json').write_text(json.dumps(dict(lockfileVersion=3,packages={'node_modules/demo':dict(version=v)})))
class Case:
    def __init__(self,id):
        self.d=d=T/str(id); self.home=h=d/'h'; self.repo=d/'a'; self.w=d/'b'; self.mark=Path(str(LOG)+str(id))
        for p in (h/'.config/squeal',h/'there',d/'r',d/'t'):p.mkdir(mode=0o700,parents=True)
        (h/'ssh').write_text(SSH);(h/'ssh').chmod(0o755)
        for k in K:install(h/k,k)
        self.env=dict(HOME=str(h),PATH=f'{h}:{node.parent}:/usr/bin:/bin',TMPDIR=str(d/'t'),XDG_RUNTIME_DIR=str(d/'r'),LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',SQUEAL_RUNNER_HOST=str(Path.cwd()/bundle))
        if which=='stable':self.env.pop('SQUEAL_RUNNER_HOST')
        self.log=[]
    def do(self,cwd,*args,ok=True):
        p=sp.run(args,cwd=cwd,env=self.env,text=True,capture_output=True,timeout=44)
        self.log.append((str(args[0]).split('/')[-1],p.returncode,(p.stdout+p.stderr).strip()[-530:]))
        if ok and p.returncode:raise ValueError(self.log[-1])
        return p
    def sq(self,w,*args,ok=True):return self.do(w,*cli,*args,ok=ok)
    def setup(self):
        d=self.repo;d.mkdir();install(d,'answers')
        (d/FILE).write_text(TEST);(d/'.gitignore').write_text('node_modules/\n')
        (d/'package.json').write_text(json.dumps(dict(name='fixture',private=True,engines=dict(node='>=22.19.0'))))
        (d/'squeal.config.json').write_text(json.dumps(dict(nodeTest=[dict(name='app',include=['**/*.test.mjs'])],env=dict(allowlist=['PROBE_COLOR']),coverage=dict(enabled=False),complexity=dict(enabled=False),baseline=dict(onStart='lookup-only'))))
        self.do(d,'git','init','-qb','main');self.do(d,'git','add','.')
        self.do(d,'git','-c','user.name=probe','-c','user.email=probe@example.org','commit','-qm','first')
        time.sleep(3)
        self.sq(d,'ci','record','--out',T/'parts','--','sh','-c','node --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr '+FILE)
        print('CI',self.log[-1]);self.sq(d,'ci','export','--parts',T/'parts','--out',T/'ci.json.gz');print('Export',self.log[-1])
    def guest(self,k,plan,start,mode):
        h=self.home;(h/'kind').write_text(k)
        lane=dict(target='fake',runners=['node-test'],lanes='all',start=start,planning=plan,environmentMode=mode,whenLost='not-run',diskCheck=dict(enabled=False))
        (h/'.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(self.repo):lane})))
    def snapshot(self,w):
        p=self.sq(w,'status','--json',FILE,ok=False); j=json.loads(p.stdout); sel=j.get('selection',{})
        files=sel.get('testFiles',[])
        state=next((f.get('verdict','?') if f['state']=='current' else f['state'] for f in files if f['path']==FILE),'none')
        return (state,sel.get('result'),sel.get('reason'),j.get('testFileCounts',{}).get('current'))
    def stamps(self):return [json.loads(l) for l in self.mark.read_text().splitlines()] if self.mark.exists() else []
    def force(self,w,seconds=6):
        i=len(self.stamps());p=self.sq(w,'run','--all','--force','--wait',str(seconds*1000),ok=False)
        events=self.stamps()[i:]; seen=events[-1] if events else None
        if seen and not seen[0].startswith(str(self.home/'there')+'/'): raise ValueError(('not remote',seen))
        return (('pass' if seen[1:]==['v26.13.0',1,'blue'] else 'fail') if seen else 'no-run',p.returncode,seen[1:] if seen else None)
    def seed(self,source,k):
        a=self.repo; w=self.w
        self.do(self.d,'git','clone','-q',T/'seed/a',a);install(a,'answers')
        if source=='ci':
            self.w=a;self.sq(a,'import',T/'ci.json.gz');return
        self.do(a,'git','worktree','add','--detach','-q',w,'HEAD');install(w,'answers')
        if source=='guest':self.guest('answers','remote','eager','match-local')
        try:
            self.sq(a,'start');time.sleep(1.35)
            self.sq(a,'run','--all','--force','--wait','15000',ok=False)
            ss=self.snapshot(a); marks=self.stamps()
            assert ss[0]=='pass' and marks and ('/there/' in marks[-1][0])==(source=='guest'),(ss,marks)
        finally:self.sq(a,'stop',ok=False)
    def cell(self,source,plan,start,mode,k):
        self.seed(source,k);w=self.w
        self.guest(k,plan,start,mode)
        n=len(self.stamps()); self.sq(w,'start'); time.sleep(2.4 if start=='eager' else 1.3)
        before=self.snapshot(w);ran=len(self.stamps())-n
        fresh=self.force(w);msg=self.log[-1][2];after=self.snapshot(w)
        bad=before[0]=='pass' and fresh[0]=='fail'
        return dict(before=before,auto=ran,fresh=fresh,after=after,bad=bad,msg=msg[:260] if bad or k=='answers' and fresh[0]!='pass' else '')
def run(ix):
    i,x=ix;c=Case(i)
    try:
        r=c.cell(*x);print('ROW',json.dumps([i,*x,r]));return 1
    except Exception as e:
        print('ERROR',i,x,repr(e),c.log[-5:]);return 0
    finally:
        if c.w.is_dir():c.sq(c.w,'stop',ok=False)
c=Case('seed');c.setup()
rows=list(itertools.product(['ci','peer','guest'],['local','remote'],['eager','on-demand'],['match-local','remote-key'],K))
rows=[rows[i] for i in [0,1,2,3,4,5,9,24,48,96]]
with ThreadPoolExecutor(4) as pool:count=sum(pool.map(run,enumerate(rows)))
print('SUMMARY',count,len(rows));assert count==len(rows)
