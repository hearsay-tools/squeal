from hunt import *
import shutil

def probe(side,observe,ignored):
 _,_,_,_,f,change=sample(24)
 f['vitest.config.mjs']=f['vitest.config.mjs'].replace("[project('a'),project('b')]","[project('a')]")
 f={k:v for k,v in f.items() if not k.startswith('b0.') and not k.startswith('b1.')}
 if ignored:f['.gitignore']+='gen/\n'
 f['gen/marker']='file'; f['hub.mjs']=f['hub.mjs'].replace('./made.cjs','./gen/made.cjs');f['deep.cjs']='module.exports=1;'
 config=json.loads(f['squeal.config.json']);config['observe']={'runtimeInputs':observe};f['squeal.config.json']=json.dumps(config)
 f['hub.mjs']=f['hub.mjs'].replace('export default require','export default () => require')
 f['a0.test.mjs']=f['a0.test.mjs'].replace('[a,b]',"[Number(typeof a==='function'),b]")
 f['a1.test.mjs']=f['a1.test.mjs'].replace('[a,b]','[a(),b]')
 base=T/f'probe{side}{observe}{ignored}'; root=prep(base,f); (base/'armed').touch()
 cli=['node',T/side/'dist/cli/squeal.mjs'] if side=='STABLE' else [BIN]
 def sq(*args):return run(root,side,*cli,*args,ok=False)
 try:
  print('START',side,observe,ignored,sq('start')[:120]);start=time.monotonic()
  while not (base/'entered').exists():
   if time.monotonic()-start>14:raise ValueError(('no start',sq('status','--full')[-650:]))
   time.sleep(.02)
  time.sleep(1.0); (base/'armed').unlink();put(root,{'gen/made.cjs':"module.exports=require('../deep.cjs');"})
  while time.monotonic()-start<14:
   keys,s,saved=read(root)
   if side=='STABLE' and not s and (root/'.git/squeal/store.sqlite').exists():
    with contextlib.closing(sqlite3.connect(f"file:{root}/.git/squeal/store.sqlite?mode=ro",uri=True)) as c:
     print('COUNTS', c.execute('select count(*) from test_file_keys').fetchone(),c.execute('select count(*) from known_states').fetchone())
   if len(s)==2:break
   time.sleep(.12)
  assert (base/'left').exists() and len(s)==2 and sum(s.values())==2,(s,sq('status','--full')[-450:])
  print('INITIAL',side,observe,ignored,'missing deep',[p for p,x in keys.items() if 'deep.cjs' not in x[1]])
  time.sleep(.65); put(root,{'deep.cjs':'module.exports=0;'})
  time.sleep(.6);said=sq('status','--wait','12000','a1.test.mjs');time.sleep(2.2);k2,s2,sav2=read(root);truth=plain(root)
  print('CHECK',side,observe,ignored,'plain pass',sum(truth.values()),'saved passes at listed key',[p for p,k,v in sav2 if v and k2.get(p,[None])[0]==k], 'current passes',[p for p,v in s2.items() if v],'unsettled',2-len(s2), 'named',said[-270:])
 finally:
  if side=='STABLE':
   print('FILES',[x.name for x in (root/'.git/squeal').iterdir()][:40])
   for p in (root/'.git/squeal').rglob('*.log'):
    print('LOG',p.name,p.read_text(errors='replace')[-600:])
  sq('stop')
for observe,ignored in [(False,True),(True,True),(False,False)]:
 for side in ['HEAD','BASE','STABLE']:
  try: probe(side,observe,ignored)
  except Exception: traceback.print_exc()
