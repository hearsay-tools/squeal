import json,pathlib,subprocess,sys
bad=0
for package,test,name in [('squeal-engine','assembly','engine'),('squeal-remote','remote','remote')]:
 p=subprocess.Popen(['cargo','test','--locked','-j','2','-p',package,'--test',test,'--no-run','--message-format=json'],cwd='subject/rust',stdout=subprocess.PIPE,text=True)
 with pathlib.Path(name+'-build.jsonl').open('w')as log:
  for line in p.stdout:
   log.write(line);log.flush()
   try:r=json.loads(line)
   except ValueError:print(line,end='',flush=True);continue
   if r.get('reason')=='compiler-message':print(r['message'].get('rendered',''),end='',flush=True)
 bad|=int(p.wait()!=0)
sys.exit(bad)
