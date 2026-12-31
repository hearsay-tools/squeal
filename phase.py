from review1272 import *
def cycle(p,tag,num):
 p.tag=tag;log(p.case,tag,'iteration',num)
 if tag=='beta':p.env.pop('SQUEAL_RUNNER_HOST',None)
 else:p.env['SQUEAL_RUNNER_HOST']=str(p.host)
 before=clock();p.run('start');p.snap('first');rc,_=p.run('status',file);log(p.case,tag,'time through file ms',num,rc,round((clock()-before)*1e3,1));sleep(1.3);p.run('status',file);p.snap('settled');p.run('stop')
def quiet(n):
 ps={}
 for tag in ['base','head']:
  src=code().replace(".sort().join(',')",'.length').replace('names!=="one"',f'names!=={n}')
  p=Project(tag,'quiet'+str(n),src); ps[tag]=p;d=p.root/'out';d.mkdir()
  for i in range(n):(d/f'item-{i:06d}.js').touch()
  log(p.case,tag,'names',len(os.listdir(d)),p.git('status','--porcelain'));p.seed()
 for rep in range(4):
  for tag in (['base','head'] if rep%2==0 else ['head','base']):cycle(ps[tag],tag,rep)
def upgrade():
 p=Project('beta','upgrade');(p.root/'out').mkdir();(p.root/'out/one').touch();p.env.pop('SQUEAL_RUNNER_HOST',None);p.seed()
 for i,tag in enumerate(['head','head','beta','head']):cycle(p,tag,i)
for test in [lambda:quiet(1),lambda:quiet(20000),upgrade]:
 try:test()
 except Exception:log('probe error',traceback.format_exc())
