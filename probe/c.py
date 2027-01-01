from project import *
from collections import Counter
f=Project('head','vitest',True)
f.put('fix/kept.txt','kept');names=[]
def test(name,body=''):
 names.append(name)
 f.put('test/'+name+'.test.mjs',"""import {test,expect} from 'vitest';import fs from 'node:fs';import {mkdir,mkdtemp,writeFile,readFile,rm} from 'node:fs/promises';import {broken} from '../src/flag.mjs';
test('probe',async()=>{\n"""+f.logger(name)+body+"\nexpect(broken).toBe(false);},20000);\n")
for m,n in [('sync','time'),('sync','fixed'),('await','time'),('await','nano'),('await','pid'),('await','uuid'),('await','fixed'),('flat','time'),('then','time'),('deep','time'),('left','time'),('mkdtemp','time')]:
 suffix={'time':"Date.now()+'-'+Math.random().toString(36).slice(2)",'nano':"Buffer.from(crypto.getRandomValues(new Uint8Array(12))).toString('hex')",'pid':"'p'+process.pid",'uuid':'crypto.randomUUID()','fixed':"'fixed'"}[n]
 body="const d='fix/.tmp/"+('await' if m=='left' else m)+"-'+"+suffix+';'+{'sync':'fs.mkdirSync(d,{recursive:true});','then':'await mkdir(d,{recursive:true}).then(()=>1);','deep':"await mkdir(d+'/a/b',{recursive:true});",'flat':"fs.mkdirSync('fix/.tmp',{recursive:true});await mkdir(d);"}.get(m,'await mkdir(d,{recursive:true});')
 if m=='mkdtemp':body="fs.mkdirSync('fix/.tmp',{recursive:true});const d=await mkdtemp('fix/.tmp/t-');"
 body+="await writeFile(d+'/f','1');expect(await readFile(d+'/f','utf8')).toBe('1');expect(fs.existsSync(d+'/none')).toBe(false);await new Promise(r=>setTimeout(r,300));"
 if m!='left':body+='await rm(d,{recursive:true});'
 test(m+'-'+n,body)
test('plain');test('plain2')
def edit(i):f.put('src/flag.mjs','export const broken = '+json.dumps(i==3)+'; //'+str(i)+'\n')
edit(0)
try:
 f.start();time.sleep(10);r=f.run(f.cli,'run','--all','--wait');print('INITIAL',r.returncode,r.stdout[-500:],r.stderr[-300:]);pos=0
 for i in range(5):
  if i:edit(i)
  end=time.monotonic()+80; last=time.monotonic();n=pos
  while time.monotonic()<end:
   time.sleep(.5); count=len(f.runs())
   if count!=n:n=count;last=time.monotonic()
   if n>=pos+14 and time.monotonic()-last>12:break
  said=f.status();ran=Counter(f.runs()[pos:]);pos+=sum(ran.values());truth='fail' if i==3 else 'pass';hits=sum(said.get(k)==truth for k in names)
  print('C',i,truth,hits,'/14','runs',sum(ran.values()),dict(ran),said,flush=True)
  if hits!=14:f.debug()
 time.sleep(60);print('C idle',len(f.runs())-pos)
finally:f.stop()
