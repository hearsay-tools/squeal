import hunt
from hunt import *
# seed 1379400..1379503, eight of each, both plugin settings per variety
kinds='add remove rename require-add require-drop glob glob-drop prefer fallback import-add export-drop alias-add virtual-drop'.split()
def again(seed):
 kind=kinds[((seed-400)//2)%len(kinds)]
 _,n,plugin,delay,f,_=sample(seed)
 f['leaf.mjs']="export {default} from './good.mjs';"
 extra="import 'by-importer';\n" if plugin else ''
 for name in ['lib/index.mjs','lib/package.json']:f.pop(name,None)
 f['hub.mjs']="export {default} from './leaf.mjs';"; change={'leaf.mjs':None}
 if kind=='add':del f['leaf.mjs']; change={'leaf.mjs':"export {default} from './deep.cjs';"}
 if kind=='rename':change['renamed.mjs']=f['leaf.mjs']
 if kind.startswith('require') or kind in ['prefer','fallback']:
  target='./made' if kind in ['prefer','fallback'] else './made.cjs'
  f['hub.mjs']="import {createRequire} from 'node:module'; const require=createRequire(import.meta.url); export default require('"+target+"');"
  if target=='./made':
   # Use JSON index to avoid any ESM/CJS ambiguity in the module package.
   f['made/index.json']='0'; change={'made.json':'1'}
  else:change={'made.cjs':"module.exports=require('./deep.cjs');"}
  if kind in ['require-drop','fallback']: f.update(change); change={k:None for k in change}
 if kind.startswith('glob'):
  f['hub.mjs']="export default Object.keys(import.meta.glob('./part/*.mjs')).length;";change={'part/next.mjs':'export default 5;'}
  if kind=='glob-drop':f.update(change);change={'part/next.mjs':None}
 if kind=='import-add':
  f['hub.mjs']="export {default} from '#lib';";del f['good.mjs'];change={'good.mjs':"export {default} from './deep.cjs';"}
 if kind=='export-drop':
  f.update({'lib/package.json':'{"name":"local-lib","type":"module","exports":"./index.mjs"}', 'lib/index.mjs':"export {default} from './part.mjs';", 'lib/part.mjs':"export default 1;", 'hub.mjs':"export {default} from 'local-lib';"});change={'lib/part.mjs':None}
 if kind=='alias-add':
  f['hub.mjs']="export {default} from 'side';";del f['good.mjs'];change={'good.mjs':"export {default} from './deep.cjs';"}
 if kind=='virtual-drop':
  f['hub.mjs']="export {default} from 'virtual:sample';";f['vitest.config.mjs']=f['vitest.config.mjs'].replace("return `export default ${fs.readFileSync(at('watched.txt'),'utf8')}`", "return `export {default} from '/leaf.mjs'`")
 f['hub.mjs']=extra+f['hub.mjs']
 return kind,n,plugin,delay,f,change
hunt.sample=again
bad=0;summary={}
for seed in range(400+int(sys.argv[1]),504,2):
 if seed not in (424,425,450,451,476,477,482,483,502,503): continue
 try:
  row=sequence(seed);errors=row['errors'];print('SEED',seed,row['kind'],row['projects'],row['plugin'],row['HEAD']['timing'],row['BASE']['timing'],sum(row['truth'].values()),errors)
  for e in errors:summary[e]=summary.get(e,0)+1
  if errors:print('DELTA',seed,'head vs base keys',row['HEAD']['keys']==row['BASE']['keys'],'current',row['HEAD']['current'],row['BASE']['current'],'truth',row['truth'])
 except Exception as ex:
  traceback.print_exc();row={'seed':seed,'exception':str(ex)};bad+=1
 with (T/'rows.jsonl').open('a') as stream:print(json.dumps(row),file=stream)
print('SUMMARY',summary,'incomplete',bad)
if bad or summary:sys.exit(1)
