from w import *
import gzip
A='test/config.test.mjs'; B='test/list.test.mjs';C='test/both.test.mjs';D='test/control.test.mjs'
listing=T+"it('list',()=>expect(readdirSync('out').length).toBe(1));\n"
files={A:CFG,B:listing,C:CFG+listing[len(T):],D:T+"it('ok',()=>{});",'out/one':''}; cfg=dict(complexity=dict(enabled=False),baseline=dict(onStart='lookup-only'))
p=World('producer',files,cfg);p.g('config','test.mode','good');p.env['CI']='true';parts=p.b/'parts';bundle=p.b/'o.gz'
for args in [('ci','record','--out',parts,'--','node',Path.cwd()/'node_modules/vitest/vitest.mjs','run'),('ci','export','--parts',parts,'--out',bundle)]:
 r=p.sq(*args);log('PRODUCE',args,r[:3]);assert r[0]==0
b=json.loads(gzip.decompress(bundle.read_bytes()));log('BUNDLE',[(x['path'],x.get('gitKind'),x.get('observed'),x.get('closure')) for x in b['testFiles']]);assert len(b['testFiles'])==4
for k in ['config','folder','both','same']:
 s=World('import'+k,{},cfg);s.g('clone','-q','--no-local',p.trees[0],s.b/'dest');s.trees=[s.b/'dest'];s.state=s.trees[0]/'.git/squeal';(s.trees[0]/'node_modules').mkdir();(s.trees[0]/'node_modules/vitest').symlink_to(Path.cwd()/'node_modules/vitest');s.put('out/one','');git=k in ('config','both');listed=k in ('folder','both');s.g('config','test.mode','bad' if git else 'good');want={A:git,B:listed,C:git or listed,D:False}
 if listed:s.put('out/two','')
 def snap(label):
  log('IMPORT',k,label,'keys',s.q('select path,refused from import_rekeys'),'origin',s.q("select test_path,validity,outcome,origin_kind from known_states join checks on checks.id=check_id where kind='file'"));
  for path in want:
   c,st,m=s.named(path);log('READ',k,label,path,c,st,m);check(not want[path] or c!=0,k+' '+label+' '+path+' no wrong pass')
 try:
  s.start();time.sleep(2);r=s.sq('import',bundle);log('IMPORT',k,r[:3]);assert r[0]==0;snap('initial');s.sq('stop');s.start();snap('restart');time.sleep(2);snap('settled');log('RUNS before wait',k,s.runs());
  for path in want:
   c,st,m=s.named(path,wait=20000);check(c==int(want[path]),k+' '+path+' verdict',c,st,m)
  log('RUNS',k,s.runs());
 finally:s.sq('stop')
end()
