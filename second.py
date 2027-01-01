from rv import *
def second(s):
 outside=s.out/'bad.mjs'; edits=[]
 def add(name,path,code,old=None,body='export default 2;',pre=''):
  file=name+'.test.mjs';s.spec(file,[(name,code)],load+pre)
  if old is not None:s.put(path,old)
  edits.append((name,file,path,body))
 for name in ['shadow','removed','recreated','foreign']:
  path=s.out/name/'file.mjs';s.put(path,'export default (;')
  add(name,str(path)[1:],f"const value=await load('{path}')")
 add('inside','tmp/sub/module.mjs',"const value=await load(import.meta.dirname+'/tmp/sub/module.mjs')")
 for top in ['usr','lib']:
  add(top,top+'/feature.mjs',f"const value=await load('/{top}/feature.mjs')")
 # A link from outside back into the execution root, not the donor on a loopback run.
 code=f"const link='{s.out}/'+(process.env.ORACLE1337?'fresh':'guest');if(!fs.existsSync(link))fs.symlinkSync(import.meta.dirname+'/src',link);"
 add('back','src/broken.mjs',code+"const value=await load(link+'/broken.mjs')",'export default (;')
 # A failed outside import whose in-project dependency is both read and used before it throws.
 code=f"const m='{s.out}/'+(process.env.ORACLE1337?'fresh':'guest')+'.mjs';fs.writeFileSync(m,`import v from '${{import.meta.dirname}}/src/flag.mjs'; if(!v) throw Error('off'); export default v;`); const value=await load(m)"
 add('dep','src/flag.mjs',code,'export default 0;')
 edits.append(('dep','dep.test.mjs','src/flag.mjs','export default 0; //fixed'))
 # An outside scratch dir through which the outside file is reached, followed by its in-tree shadow.
 (s.b/'via').symlink_to(s.out);alias=s.b/'via/bad.mjs'
 add('via',str(alias)[1:],f"const value=await load('{alias}')")
 if not s.start(13):print('INCOMPLETE',s.tag);print(s.sql('select test_path,full_name,outcome,validity from known_states s join checks c on s.check_id=c.id')); 
 for name,file,path,body in edits:
  d=s.out/name
  if name in ['removed','recreated','foreign']:
   d.rename(s.b/('past-'+name))
   if name=='recreated':s.put(d/'file.mjs','export default ( ;')
   if name=='foreign':sp.run(['node','-e',"const fs=require('fs');fs.mkdirSync(process.argv[1]);fs.writeFileSync(process.argv[1]+'/file.mjs','throw Error(3)')",d],check=True)
  if not s.edit(name,file,path,body,limit=1.5 if s.side!='S' else .75):print('MISS',s.tag,name,s.sq('status',file)[:450]);
def link(s):
 # A relative path in the tree goes out and back, the in-project file changes.
 (s.r/'via').symlink_to(s.out);s.put('inner/x.mjs','export default (;')
 code=f"const p='{s.out}/'+(process.env.ORACLE1337?'fresh':'live');if(!fs.existsSync(p))fs.symlinkSync(import.meta.dirname+'/inner',p);const value=await load('./via/'+p.split('/').pop()+'/x.mjs')"
 s.spec('via.test.mjs',[('outandback',code)],load)
 if not s.start(8):print('INCOMPLETE-LINK',s.tag)
 s.edit('outandback','via.test.mjs','inner/x.mjs')
def roots(s):
 s.put('vitest.config.mjs',"export default {test:{cache:false,maxWorkers:2,projects:['a','b']}};")
 for x in ['a','b']:
  s.put(x+'/vitest.config.mjs',"export default {test:{name:'"+x+"',include:['*.test.mjs']}};")
  s.put(x+'/tmp/start','0')
 s.put('a/loader.mjs',load)
 s.spec('a/caller.test.mjs',[('broken',f"const value=await load('{s.out}/bad.mjs')")],"import {load} from './loader.mjs';")
 s.spec('a/near.test.mjs',[('neighbour',"const value=typeof load==='function'?0:2")],"import {load} from './loader.mjs';")
 s.spec('b/list.test.mjs',[('listed',"const value=+fs.readdirSync(import.meta.dirname+'/tmp').includes('mod.mjs')")])
 if not s.start():return
 s.edit('listed','b/list.test.mjs','b/tmp/mod.mjs');s.edit('broken','a/caller.test.mjs','a'+str(s.out/'bad.mjs'))
run(second);sys.argv[2:]=[x for x in sys.argv[2:] if x!='S'];run(link);run(roots)
