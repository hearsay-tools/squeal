import hunt
from hunt import *
kinds='esm require index public no-twin manifest alias dynamic public-late static-mixed'.split()
def one(seed):
 _,_,_,_,f,_=sample(24)
 f={k:v for k,v in f.items() if not k.endswith('.test.mjs')}
 f['vitest.config.mjs']=f['vitest.config.mjs'].replace("[project('a'),project('b')]","[project('a')]").replace("if(id.endsWith('/held.mjs')", "if(id.endsWith('/hub.mjs') && fs.existsSync(at('../armed'))) fs.writeFileSync(at('../hub'),String(Date.now())); if(id.endsWith('/held.mjs')")
 kind=kinds[((seed-600)//2)%len(kinds)];drop=seed%2;observe=seed>=620
 config=json.loads(f['squeal.config.json']);config['observe']={'runtimeInputs':observe};f['squeal.config.json']=json.dumps(config)
 target='made.mjs';value="export {default} from './good.mjs';"
 code="export {default} from './made.mjs';";lhs='a';rhs='b';expected='1'
 if kind=='alias': target='good.mjs';value='export default 1;';code="export {default} from 'side';";del f[target]
 if kind=='dynamic':code="export default async()=> (await import('./made.mjs')).default;";lhs='await a()';rhs='await b()'
 if kind in ['require','index','manifest']:
  target='made.cjs';value="module.exports=require('./deep.cjs');";name='./made.cjs'
  if kind=='index':name='./made';target='made.json';value='1';f['made/index.json']='0'
  if kind=='manifest':name='./made';target='made/package.json';value='{"main":"./main.cjs"}';f['made/main.cjs']='module.exports=1;';f['made/index.json']='0'
  code="import {createRequire} from 'node:module';const require=createRequire(import.meta.url);export default require('"+name+"');"
 if kind in ['public','no-twin','public-late','static-mixed']:
  target='a.txt';value='root';code="export {default} from '/a.txt?raw';";expected="'public'"
  if kind!='no-twin':f['public/a.txt']='public'
 f['hub.mjs']=code;f['held.mjs']=code
 if kind=='public-late':f['hub.mjs']="export default ()=>require.resolve('./a.txt');";lhs="typeof a==='function'?'public':'bad'"
 if kind=='static-mixed':f['hub.mjs']="export default ()=>import('/a.txt?raw');";lhs="typeof a==='function'?'public':'bad'"
 f['a0.test.mjs']="import {it,expect} from 'vitest';import a from './hub.mjs';import b from './held.mjs';it('read',async()=>{expect(["+lhs+","+rhs+"]).toEqual(["+expected+","+expected+"])})"
 change={target:value}
 if drop:f.update(change);change={target:None}
 assert (target in f)==bool(drop)
 return kind+('-drop' if drop else '-add'),1,observe,random.Random(1379000+seed).randrange(360,2290),f,change
hunt.sample=one
def raw(seed,side):
 kind,_,_,offset,f,change=one(seed);base=T/f'raw{seed}'/side
 f['vitest.config.mjs']=f['vitest.config.mjs'].replace('resolve,3000','resolve,930')
 root=prep(base,f);cold=prep(base/'cold',{k:v for k,v in (f|change).items() if v is not None})
 src=T/('candidate' if side=='HEAD' else 'repaired')
 said=run(src,side,'node','--import','tsx','walk.mts',root,cold,json.dumps(change),str(offset//3))
 return json.loads(said.split('RESULT ')[1].splitlines()[0])
bad=0;summary={}
for seed in range(600+int(sys.argv[1]),640,2):
 try:
  row=sequence(seed);errors=row['errors'];print('SEED',seed,row['kind'],row['plugin'],row['HEAD']['timing'],row['BASE']['timing'],sum(row['truth'].values()),errors)
  for side in ['HEAD','BASE']:
   t=T/f's{seed}'/side;row[side]['before']=int((t/'entered').read_text())+row[side]['timing'][0]-int((t/'hub').read_text())
  for e in errors:summary[e]=summary.get(e,0)+1
  if errors:print('DELTA',seed,'head vs base keys',row['HEAD']['keys']==row['BASE']['keys'],'current',row['HEAD']['current'],row['BASE']['current'],'truth',row['truth'])
 except Exception as ex:
  traceback.print_exc();row={'seed':seed,'exception':str(ex)};bad+=1
 for side in ['HEAD','BASE']:
  try:
   v=raw(seed,side);row['raw'+side]=v
   print('RAW',seed,side,v['log'],v['hot']['paths']==v['fresh']['paths'])
  except Exception as ex:traceback.print_exc();bad+=1
 with (T/'rows.jsonl').open('a') as stream:print(json.dumps(row),file=stream)
 if bad>=5:break
print('SUMMARY',summary,'incomplete',bad)
if bad or summary:sys.exit(1)
