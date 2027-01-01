from hunt import *
def exercise(side,mode,ignored,observe):
 _,_,_,_,f,_=sample(24)
 f['vitest.config.mjs']=f['vitest.config.mjs'].replace("[project('a'),project('b')]","[project('a')]")
 f={k:v for k,v in f.items() if not k.endswith('.test.mjs')}
 if ignored:f['.gitignore']+='/a.txt\n'
 f['public/a.txt']='old';f['a.txt']='old'
 f['held.mjs']="export {default} from '/a.txt?raw';"
 f['hub.mjs']={0:"export const lookup=()=>require.resolve('./a.txt');",1:"export const lookup=()=>import('/a.txt?raw');",2:"export const lookup=()=>require('./a.txt');"}[mode]
 f['a0.test.mjs']="import {it,expect} from 'vitest';import {lookup} from './hub.mjs';import value from './held.mjs';it('read',()=>{expect(typeof lookup).toBe('function');expect(value).toBe('old')});"
 config=json.loads(f['squeal.config.json']);config['observe']={'runtimeInputs':observe};f['squeal.config.json']=json.dumps(config)
 hook=["async resolveId(id,from){ if(id===at('a.txt') && fs.existsSync(at('../armed'))){fs.writeFileSync(at('../slow'),'1');await new Promise(r=>setTimeout(r,1950));}","resolveId(id,from){"][phase]
 f['vitest.config.mjs']=f['vitest.config.mjs'].replace('resolveId(id,from){',hook)
 if phase:f['vitest.config.mjs']=f['vitest.config.mjs'].replace('async transform(code,id){',"async transform(code,id){ if(id===at('a.txt')){fs.writeFileSync(at('../slow'),'1');throw Error('Use ?raw');}")
 base=T/f'pub{phase}{side}{mode}{ignored}{observe}';root=prep(base,f); (base/'armed').touch()
 def sq(*args):return run(root,side,BIN,*args,ok=False)
 tag=(phase,side,mode,ignored,observe)
 try:
  print('START',tag,sq('start')[:20]);start=time.monotonic()
  while not (base/'entered').exists():
   if time.monotonic()-start>14:raise ValueError(('no start',sq('status','--full')[-650:]))
   time.sleep(.02)
  time.sleep(1.0); print('DELAYED',tag,(base/'slow').exists()); (base/'armed').unlink();put(root,{'a.txt':None})
  while time.monotonic()-start<15:
   keys,s,saved=read(root)
   if len(s)==1:break
   time.sleep(.12)
  print('INITIAL',tag,keys,s)
  assert (base/'left').exists() and len(s)==1 and sum(s.values())==1,(s,sq('status','--full')[-450:])
  time.sleep(.8);put(root,{'public/a.txt':'new'})
  time.sleep(.6);said=sq('status','--wait','12000','a0.test.mjs');time.sleep(1.5);k2,s2,sav2=read(root);truth=plain(root)
  print('CHECK',tag,'plain',truth,'saved',sav2,'current',s2,'key',k2,'named',said[-270:]);return s2==truth
 finally:sq('stop')
phase=int(sys.argv[1])
for mode,ignored,observe in [(0,True,False),(1,True,False),(0,True,True),(0,False,False)]:
 for side in ['HEAD','BASE']:
  try:exercise(side,mode,ignored,observe)
  except Exception: traceback.print_exc()
