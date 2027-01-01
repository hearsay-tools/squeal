from program import *
import copy,itertools

def warm(spec):
 ignored,linked,i=spec; projects=2 if i<12 else 1
 f=Fixture('w');trees=[f];f.put('.gitignore','node_modules/\n'+('out/\n' if ignored else ''));f.put('squeal.config.json','{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}');f.put('value.txt','1');cfg=dict(cache=False,include=['*.test.mjs'])
 if projects==2:cfg['projects']=[dict(test=dict(name=k,include=['*.test.mjs'],env=dict(ID=k))) for k in ['a','b']]
 f.put('vitest.config.mjs','export default '+json.dumps(dict(test=cfg)))
 for name,assertion in [('compare','x'),('constant','1')]:
  f.put(name+'.test.mjs', '''import {it,expect} from 'vitest';import fs from 'node:fs';
it('NAME',async()=>{const id='NAME'+(process.env.ID||''); const x=Number(fs.readFileSync('value.txt','utf8'));
const p=process.cwd()+'/out/'+id+'/m.mjs';fs.writeFileSync(p,'export default '+x);
const {default:y}=await import(/* @vite-ignore */ p);fs.appendFileSync('../'+process.cwd().split('/').pop()+'.log',JSON.stringify([id,x,y])+'\\n');expect(y).toBe(WANT)})'''.replace('NAME',name).replace('WANT',assertion))
 f.git('add','-A');f.git('commit','-qm','first');
 if linked:
  g=copy.copy(f);g.path=g.base/'s';g.session=str(uuid.uuid4());g.heard=[];g.env=dict(f.env,CLAUDE_PROJECT_DIR=str(g.path));f.git('worktree','add','--detach',str(g.path));(g.path/'node_modules').mkdir();(g.path/'node_modules/vitest').symlink_to(root/'node_modules/vitest');g.put('value.txt','3');trees.append(g)
 def readings(t):return [json.loads(l) for l in t.log.read_text().splitlines()] if t.log.exists() else []
 try:
  for t in trees:
   t.log=t.base/(t.path.name+'.log');
   for name in ['compare','constant']:
    for suffix in (['a','b'] if projects==2 else ['']):(t.path/'out'/(name+suffix)).mkdir(parents=True)
   t.run(binary,'start');t.hook(True)
  changed=set();deadline=now()+20
  while now()<deadline and len(changed)<len(trees):
   for t in trees:
    if t not in changed and len({l[0] for l in readings(t)})==projects*2:
     time.sleep([.02,.08,.2][i%3]);t.put('value.txt','2');changed.add(t)
   time.sleep(.025)
  for t in trees:t.hook()
  deadline=now()+15
  while now()<deadline and not all(len({l[0] for l in readings(t) if l[1]==2})>=projects*2 for t in trees):time.sleep(.12)
  time.sleep(2.4)
  states=f.sql("select c.project,test_path,outcome,validity,substr(summary,1,80) from known_states k join checks c on k.check_id=c.id where kind='test'")
  saved=f.sql("select c.project,test_path,outcome,r.revision,r.key=t.key from results r join checks c on r.check_id=c.id join test_file_keys t on c.project=t.project and c.test_path=t.path and t.worktree_id=r.worktree_id where kind='test'")
  status=[];lines=[]
  for t in trees:
   t.hook();lines.extend(readings(t));j=json.loads(t.run(binary,'status','--json','.',check=False).stdout);status.extend([(x['project'],x['path'],x['state'],x.get('verdict')) for x in j.get('selection',{}).get('testFiles',[])])
  d=dict(label=label,ignored=ignored,linked=linked,projects=projects,i=i,read=[readings(t) for t in trees],old=[l for l in lines if l[1]!=l[2]],miss=sum(projects*2-len({l[0] for l in readings(t) if l[1]==2}) for t in trees),states=states,saved=saved,status=status,heard=[t.heard for t in trees]); print('WARM',json.dumps(d),flush=True)
 finally:
  for t in reversed(trees):t.stop()
if __name__=='__main__':
 with concurrent.futures.ThreadPoolExecutor(4) as pool:
  fs=[pool.submit(warm,(a,b,i)) for i in range(15) for a,b in itertools.product([True,False],repeat=2)]
  for task in fs:
   try:task.result()
   except Exception:traceback.print_exc()
