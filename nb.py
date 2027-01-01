"""Links that lead back. One file per case; each step: change, fresh vitest, then what Squeal says by itself."""
from rv import *
import collections
P="const P=import.meta.dirname,who=process.env.ORACLE1337?'fresh':'guest';"
def step(s,name,label,op,limit):
 file=name+'.test.mjs';old=s.now().get(name);pos=len(s.seen());op();want=s.fresh(file)[name]
 mine=lambda:[x for x in s.seen()[pos:] if x.startswith(name+':')]
 s.wait(lambda:mine() and name in s.now() and s.now()[name]!=old and s.now()[name][0]==want,limit);time.sleep(.2)
 got=s.now().get(name,('none','-'));ok=got[0]==want and bool(mine())
 print('STEP',s.tag,name,label,old,'->',got,'fresh',want,'executions',','.join(mine()) or '-','OK' if ok else 'DIFF')
 if not ok:print('  SAYS',s.sq('status',file)[:420].replace('\n',' | '))
def rnd(make,imp):return P+f"const d=fs.mkdtempSync('{{out}}/n-'),ln=(t,n)=>fs.symlinkSync(t,d+'/'+n),w=(n,b)=>fs.writeFileSync(d+'/'+n,b);{make};const value=await load({imp});fs.rmSync(d,{{recursive:true}})".replace('{{','{').replace('}}','}')
def cases(s):
 o=str(s.out);r=s.r;bad='export default (;';good='export default 2;';C=[]
 def add(name,make,imp,*steps,raw=None):
  s.spec(name+'.test.mjs',[(name,raw or rnd(make,imp).replace('{out}',o))],load+"import path from 'node:path';");C.append((name,steps))
 def body(path,a=bad,b=good):s.put(path,a);return [('repair',lambda:s.put(path,b)),('back',lambda:s.put(path,a))]
 def link(at,to):
  p=r/at;p.parent.mkdir(exist_ok=True,parents=True)
  if p.is_symlink() or p.exists():p.unlink()
  p.symlink_to(to)
 add('file',"ln(P+'/src/f1.mjs','i.mjs')","d+'/i.mjs'",*body('src/f1.mjs'))
 add('ending',"ln(P+'/src/f2.mjs','i.mjs')","d+'/i'",*body('src/f2.mjs'))
 add('query',"ln(P+'/src/f3.mjs','i.mjs')","d+'/i.mjs?a=1'",*body('src/f3.mjs'))
 add('dir',"ln(P+'/src','x')","d+'/x/f4.mjs'",*body('src/f4.mjs'))
 add('relative',"ln(path.relative(fs.realpathSync(d),P+'/src/f5.mjs'),'i.mjs')","d+'/i.mjs'",*body('src/f5.mjs'))
 link('way.mjs','src/f6.mjs');add('chainin',"ln(P+'/way.mjs','i.mjs')","d+'/i.mjs'",*body('src/f6.mjs'))
 add('chainout',"ln(P+'/src/f7.mjs','k.mjs');ln(d+'/k.mjs','i.mjs')","d+'/i.mjs'",*body('src/f7.mjs'))
 link('turn.mjs','src/f6b.mjs');s.put('src/f6b.mjs',bad);s.put('src/f6c.mjs',good)
 add('retarget',"ln(P+'/turn.mjs','i.mjs')","d+'/i.mjs'",('repair',lambda:link('turn.mjs','src/f6c.mjs')),('back',lambda:link('turn.mjs','src/f6b.mjs')))
 add('notyet',"ln(P+'/src/f8.mjs','i.mjs')","d+'/i.mjs'",('comes',lambda:s.put('src/f8.mjs',good)),('goes',lambda:(r/'src/f8.mjs').unlink()))
 add('notyetdir',"ln(P+'/later','x')","d+'/x/deep/f.mjs'",('comes',lambda:s.put('later/deep/f.mjs',good)),('goes',lambda:shutil.rmtree(r/'later')))
 s.put(s.out/'far/bad.mjs',bad);s.put(s.out/'near/bad.mjs',good)
 link('via',s.out/'far');add('outinout',"ln(P+'/via','x')","d+'/x/bad.mjs'",('repair',lambda:link('via',s.out/'near')),('back',lambda:link('via',s.out/'far')))
 link('vf.mjs',s.out/'far/bad.mjs');add('outinoutfile',"ln(P+'/vf.mjs','i.mjs')","d+'/i.mjs'",('repair',lambda:link('vf.mjs',s.out/'near/bad.mjs')),('back',lambda:link('vf.mjs',s.out/'far/bad.mjs')))
 add('circleout',"ln(d+'/b.mjs','a.mjs');ln(d+'/a.mjs','b.mjs')","d+'/a.mjs'")
 link('loop.mjs','loop.mjs')
 def unloop():(r/'loop.mjs').unlink();s.put('loop.mjs',good)
 add('circlein',"ln(P+'/loop.mjs','i.mjs')","d+'/i.mjs'",('repair',unloop),('back',lambda:link('loop.mjs','loop.mjs')))
 add('above',"ln(P+'/src','x');w('i.mjs','export {default} from \"./x/f9.mjs\"')","d+'/i.mjs'",*body('src/f9.mjs'))
 add('abovemiss',"ln(P+'/src','x');w('i.mjs','export {default} from \"./x/f10.mjs\"')","d+'/i.mjs'",('comes',lambda:s.put('src/f10.mjs',good)),('goes',lambda:(r/'src/f10.mjs').unlink()))
 for n,imp in [('needs',None),('needsdirect',"P+'/src/needsdirect.mjs'")]:
  s.put(f'src/{n}.mjs',f"export {{default}} from './gone-{n}.mjs'")
  add(n,f"ln(P+'/src/{n}.mjs','i.mjs')",imp or "d+'/i.mjs'",('comes',lambda n=n:s.put(f'src/gone-{n}.mjs',good)),('goes',lambda n=n:(r/f'src/gone-{n}.mjs').unlink()))
 add('throws',"ln(P+'/src/f11.mjs','i.mjs')","d+'/i.mjs'",*body('src/f11.mjs','throw Error(3)'))
 add('index',"ln(P+'/src/box','x')","d+'/x'",*body('src/box/index.mjs'))
 for n,imp in [('pkg',"d+'/x'"),('pkgdirect',"P+'/src/pkgdirect'")]:
  s.put(f'src/{n}/package.json',j(dict(name=n,type='module',main='m.mjs')));add(n,f"ln(P+'/src/{n}','x')",imp,*body(f'src/{n}/m.mjs'))
 s.put('packages/ws/package.json',j(dict(name='ws1337',type='module',exports='./index.mjs')))
 for root in [r,s.p.home/'there']:(root/'node_modules/ws1337').symlink_to(('..' if root==r else str(r))+'/packages/ws')
 if s.remote:(s.p.home/'there/node_modules/ws1337').unlink() # the guest has no such install; local lane only
 else:add('workspace',"ln(P+'/node_modules','node_modules');w('i.mjs','export {default} from \"ws1337\"')","d+'/i.mjs'",*body('packages/ws/index.mjs'))
 add('fixeddir',None,None,*body('src/f12.mjs'),raw=P+f"const l='{o}/fix-'+who;if(!fs.existsSync(l))fs.symlinkSync(P+'/src',l);const value=await load(l+'/f12.mjs')")
 s.put('src/f13.mjs',bad);sh=o+'/shade/i.mjs'
 def unshade():(r/sh[1:]).unlink()
 add('shadow',None,None,('comes',lambda:s.put(sh[1:],good)),('goes',unshade),raw=P+f"fs.mkdirSync('{o}/shade',{{recursive:true}});if(!fs.existsSync('{sh}'))fs.symlinkSync(P+'/src/f13.mjs','{sh}');const value=await load('{sh}')")
 return C
def links(s):
 C=cases(s);full=s.side=='H'
 if not s.start(75 if full else 40):
  print('INCOMPLETE',s.tag,sorted(set(s.names)-s.now().keys()))
 counts=collections.Counter(x.split(':')[0] for x in s.seen());print('RUNS',s.tag,dict(counts));print('NOTPASS',s.tag,{k:v for k,v in s.now().items() if v[0]!='pass'})
 if full:
  a=s.seen();k=s.now();time.sleep(60);print('REST',s.tag,len(s.seen())-len(a),k==s.now())
 for name,steps in C:
  for label,op in steps if full else steps[:1]:step(s,name,label,op,12 if full else 2.5)
 print('ENDRUNS',s.tag,len(s.seen()),s.sq('status')[:500])
def selfmade(s):
 o=str(s.out);s.put('.gitignore','node_modules/\ngen-*/\n')
 def add(name,dir_):s.spec(name+'.test.mjs',[(name,P+f"const g={dir_};fs.mkdirSync(g,{{recursive:true}});fs.writeFileSync(g+'/g.mjs','export default (;');const d=fs.mkdtempSync('{o}/n-');fs.symlinkSync(g+'/g.mjs',d+'/i.mjs');const value=await load(d+'/i.mjs');fs.rmSync(d,{{recursive:true}});fs.rmSync(g,{{recursive:true}})")],load)
 add('ownfixed',"P+'/gen-a'");add('ownrandom',"fs.mkdtempSync(P+'/gen-r')")
 s.spec('owndirect.test.mjs',[('owndirect',P+"const g=P+'/gen-d';fs.mkdirSync(g,{recursive:true});fs.writeFileSync(g+'/g.mjs','export default (;');const value=await load(g+'/g.mjs');fs.rmSync(g,{recursive:true})")],load)
 s.spec('owndirectrandom.test.mjs',[('owndirectrandom',P+"const g=fs.mkdtempSync(P+'/gen-q');fs.writeFileSync(g+'/g.mjs','export default (;');const value=await load(g+'/g.mjs');fs.rmSync(g,{recursive:true})")],load)
 if not s.start(25):print('INCOMPLETE-OWN',s.tag,sorted(set(s.names)-s.now().keys()))
 a=s.seen();time.sleep(20);print('OWN',s.tag,s.now(),dict(collections.Counter(x.split(':')[0] for x in s.seen())),'more in 20 s',len(s.seen())-len(a));print(s.sq('status')[:700])
def inner(s):
 # No link of the project leads out here: with one, a module that loads outside leaves no result (032-880).
 bad='export default (;';good='export default 2;';C=[];r=s.r
 def add(name,make,*steps):s.spec(name+'.test.mjs',[(name,rnd(make,"d+'/i.mjs'").replace('{out}',str(s.out)))],load);C.append((name,steps))
 s.put('src/f9.mjs',bad);s.put('src/f9s.mjs',bad)
 add('above',"ln(P+'/src','x');w('i.mjs','export {default} from \"./x/f9.mjs\"')",('repair',lambda:s.put('src/f9.mjs',good)),('back',lambda:s.put('src/f9.mjs',bad)))
 add('abovefile',"ln(P+'/src/f9s.mjs','k.mjs');w('i.mjs','export {default} from \"./k.mjs\"')",('repair',lambda:s.put('src/f9s.mjs',good)),('back',lambda:s.put('src/f9s.mjs',bad)))
 add('abovemiss',"ln(P+'/src','x');w('i.mjs','export {default} from \"./x/f10.mjs\"')",('comes',lambda:s.put('src/f10.mjs',good)),('goes',lambda:(r/'src/f10.mjs').unlink()))
 if not s.remote:
  s.put('packages/ws/package.json',j(dict(name='ws1337',type='module',exports='./index.mjs')));s.put('packages/ws/index.mjs',bad);(r/'node_modules/ws1337').symlink_to('../packages/ws')
  add('workspace',"ln(P+'/node_modules','node_modules');w('i.mjs','export {default} from \"ws1337\"')",('repair',lambda:s.put('packages/ws/index.mjs',good)),('back',lambda:s.put('packages/ws/index.mjs',bad)))
 if not s.start(25):print('INCOMPLETE-INNER',s.tag,sorted(set(s.names)-s.now().keys()))
 print('RUNS-INNER',s.tag,dict(collections.Counter(x.split(':')[0] for x in s.seen())))
 for name,steps in C:
  for label,op in steps:step(s,name,label,op,12 if s.side=='H' else 2.5)
v=sys.argv[1]
for job in sys.argv[2:]:
 what,side,lane=job.split(':')
 s=Rig(v,side,lane=='R')
 try:globals()[what](s)
 except Exception:traceback.print_exc();print('ERROR',s.tag,s.sq('status','--full')[:650])
 finally:s.stop()
