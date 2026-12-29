import json,subprocess,pathlib,shutil
for package,target,name,extra in [('squeal-daemon','hook_process','hook-process',['--features','dev-harness']),('squeal-policy','contract','policy-contract',[])]:
 p=subprocess.Popen(['cargo','test','--locked','-j','6','-p',package,*extra,'--test',target,'--no-run','--message-format=json'],cwd='rust',stdout=subprocess.PIPE,text=True)
 executable=None
 for line in p.stdout:
  try: row=json.loads(line)
  except ValueError: print(line,end='');continue
  if row.get('reason')=='compiler-artifact' and row.get('target',{}).get('name')==target and row.get('executable'):executable=row['executable']
  if row.get('reason')=='compiler-message':print(row.get('message',{}).get('rendered',''))
 assert p.wait()==0 and executable,(package,executable)
 pathlib.Path('review-bin').mkdir(exist_ok=True)
 shutil.copy2(executable,'review-bin/'+name)
 print(json.dumps({'package':package,'target':target,'executable':executable}))
