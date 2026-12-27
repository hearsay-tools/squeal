"""Planned complete series, no green-until-success retries; one exact test per call."""
import argparse,collections,json,os,pathlib,re,signal,subprocess,time
p=argparse.ArgumentParser();p.add_argument('--part',required=True);p.add_argument('--rounds',type=int,required=True);p.add_argument('--ids',nargs='+');a=p.parse_args()
root=pathlib.Path.cwd();out=root/'review-repetitions';out.mkdir(exist_ok=True)
manifest=json.loads((root/'review-probes/scripts/review-macos-list/test-manifest.json').read_text())
groups={'cli':range(1,6),'store':range(6,14),'lib':range(14,21),'service':range(21,23),'engine-process':range(25,29),'engine-remote':[23,24,29,30,31],'extra':range(32,35)}
tests=[t for t in manifest['tests'] if int(t['id'][1:]) in groups[a.part]]
if a.ids: tests=[t for t in tests if t['id'] in a.ids]
assert tests
path=root/'rust/crates/squeal-watch/src/fsevents.rs';head=path.read_bytes()
subprocess.run(['git','fetch','--depth=1','origin',manifest['base']],check=True)
base=subprocess.check_output(['git','show',manifest['base']+':rust/crates/squeal-watch/src/fsevents.rs'])
rows=[]
def run(cmd,log,timeout=240):
 start=time.monotonic()
 with log.open('wb') as f:
  proc=subprocess.Popen(cmd,cwd=root/'rust',stdout=f,stderr=subprocess.STDOUT,start_new_session=True)
  try:code=proc.wait(timeout=timeout);timed=False
  except subprocess.TimeoutExpired:
   os.killpg(proc.pid,signal.SIGKILL);proc.wait();code=None;timed=True
 return code,timed,round(time.monotonic()-start,3),log.read_text(errors='replace')
try:
 for leg,source in [('head',head)]:
  path.write_bytes(source)
  for test in tests:
   # Compile/select once with a larger cold-cache deadline, then keep every repetition.
   command=test['argv'];command=command[:2]+['-j','2']+command[2:]
   listing=command.copy();listing[listing.index('--nocapture')]='--list'
   code,timed,seconds,text=run(listing,out/f'{leg}-{test["id"]}-selection.log',1800)
   found=len(re.findall(r'^'+re.escape(test['name'])+r': test$',text,re.M))
   rows.append(dict(kind='selection',leg=leg,test=test['id'],selected=found,code=code,timed=timed,seconds=seconds))
   print(json.dumps(rows[-1]),flush=True)
  for n in range(a.rounds):
   for test in tests:
    if n+1 <= {'T23': 27, 'T24': 27, 'T29': 26, 'T30': 26, 'T31': 26}.get(test['id'],0):continue
    command=test['argv'];command=command[:2]+['-j','2']+command[2:]
    code,timed,seconds,text=run(command,out/f'{leg}-{test["id"]}-{n+1:02d}.log')
    ran=bool(re.search(r'^running 1 test$',text,re.M));passed=code==0 and ran and bool(re.search(r'test result: ok\. 1 passed; 0 failed; 0 ignored;',text))
    row=dict(kind='repetition',leg=leg,test=test['id'],name=test['name'],round=n+1,code=code,timed=timed,seconds=seconds,executed=int(ran),passed=passed)
    rows.append(row);print(json.dumps(row),flush=True);(out/'rows.json').write_text(json.dumps(rows,indent=2))
finally:path.write_bytes(head)
summary={leg:dict(attempted=sum(r['kind']=='repetition' and r['leg']==leg for r in rows),executed=sum(r.get('executed',0) for r in rows if r['leg']==leg),passed=sum(r.get('passed',False) for r in rows if r['leg']==leg)) for leg in ('base','head')}
(out/'summary.json').write_text(json.dumps(dict(part=a.part,rounds=a.rounds,selected=[t['id'] for t in tests],versions=summary),indent=2));print(json.dumps(summary),flush=True)
raise SystemExit(summary['head']['attempted']!=18 or summary['head']['passed']!=18)
