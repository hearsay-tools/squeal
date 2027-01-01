import json,subprocess as sp,os,tempfile,collections
from pathlib import Path as P
root=P.cwd();temp=P(os.environ['TMPDIR']);kit=temp/'kit/review-api.cjs';sides=['plain','base','head']
def sample(side,mode,form='',variant=''):
 h=P(tempfile.mkdtemp());p=h/'p';p.mkdir();(h/'log').mkdir();d=p/'d';d.mkdir()
 for n in range(10000 if mode=='time' else 1):(d/str(n)).write_text('x')
 env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h))
 if side!='plain':
  rec=(root if side=='head' else temp/'base')/'plugins/claude-code/dist/observe/recorder.cjs'
  env.update(NODE_OPTIONS='--import '+rec.as_uri(),SQUEAL_OBSERVE=json.dumps(dict(out=str(h/'log'),root=str(p),file=str(p/'a.test.js'),skip=[])))
 args=['node']+(['--frozen-intrinsics'] if variant=='intrinsics' else [])+[str(kit),mode,form,variant]
 try:a=sp.run(args,cwd=p,env=env,capture_output=True,text=True,timeout=40)
 except sp.TimeoutExpired:return 'timeout'
 if a.returncode or not a.stdout.strip():return ['exit',a.returncode,a.stderr[:400]]
 if side!='plain' and not list((h/'log').glob('*.ndjson')):print('NO RECORD',side,mode,form,variant)
 return json.loads(a.stdout.strip().splitlines()[-1])
tables=[sample(s,'table') for s in sides];assert all(isinstance(t,dict) for t in tables),str(tables)[:250]
for s,t in zip(sides,tables):
 print('META',s,t.pop('meta'))
 for f in ('sync','cb','promise','promisify'):
  print('TABLE',s,f,[k.split('/')[1:] for k in []],collections.Counter((k.split('/')[1],(v.get('error') or ['','ok'])[1],v['trace'][0]) for k,v in t.items() if k.startswith(f+'/')))
for i,j in [(0,1),(0,2),(1,2)]:
 diffs=[];stacks=[]
 for key,v in tables[i].items():
  w=tables[j][key]
  if v['frames']!=w['frames']:stacks.append(key)
  if any(v.get(k)!=w.get(k) for k in (v.keys()|w.keys())-{'frames'}):diffs.append(key)
 print('COMPARE',sides[i],sides[j],len(tables[i]),'diffs',len(diffs),diffs,'stacks',len(stacks),collections.Counter(k.split('/')[0] for k in stacks))
 for k in diffs[:4]:print('DELTA',k,[{a:b for a,b in tables[s][k].items() if a!='frames'} for s in [i,j]])
 for f in ['sync','cb','promise','promisify']:
  l=next((k for k in stacks if k.startswith(f+'/')),None)
  if l:print('STACKDELTA',l,[tables[s][l]['frames'][:5] for s in [i,j]])
for v in ('custom','map','lockedHook','zero','none','limit','getter','freeze','intrinsics'):
 for f in ('sync','cb','promise'):print('HOOK',v,f,*[sample(s,'stack',f,v) for s in sides])
for f in ('fake','extra','graceful','rimraf','memfs'):print('LIB',f,*[sample(s,'lib',f) for s in sides])
for n in range(3):
 for f in ('sync','cb','promise'):
  print('TIME',n,f,{s:sample(s,'time',f) for s in sides[n:]+sides[:n]})
