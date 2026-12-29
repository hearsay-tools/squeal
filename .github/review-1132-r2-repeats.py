import os,pathlib,subprocess,json,time
for n in range(20):
 p=subprocess.run(['python3','-u',str(pathlib.Path(__file__).with_name('review-1132-r2-boundary.py'))],capture_output=True,text=True,timeout=70)
 if p.returncode:
  print(json.dumps(dict(kind='harness-error',mode=os.environ['PROBE_MODE'],n=n,code=p.returncode,stdout=p.stdout,stderr=p.stderr)),flush=True)
  raise SystemExit(p.returncode)
 for line in p.stdout.splitlines():
  row=json.loads(line);row['n']=n;print(json.dumps(row),flush=True)
