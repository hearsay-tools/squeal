import sys,json,threading,traceback,os,signal
from pathlib import Path
from fixture import *
from run import config,fixture,emit,answer

def require(want,why):
 if not want: raise AssertionError(why)

def marked(x,stage,package=True):
 config(x,package=package)
 p=x.root/'vitest.config.mjs'
 t=opt(p).replace("mark('config-enter');","mark('config-enter:'+process.pid+':'+Date.now());")
 # Hold the selected phase until the controller releases it. Plain Vitest sees the release.
 needle={ 'recreate':"mark('config-before');",'config-loaded':"mark('config-loaded:'+e.OPT);",'resolved':"mark('resolved')"}[stage]
 hold=f"for(let i=0;i<2000&&!fs.existsSync('{x.go}');i++)await new Promise(r=>setTimeout(r,5));"
 if stage=='resolved':t=t.replace('configResolved(){', 'async configResolved(){').replace(needle,needle+';'+hold)
 else:t=t.replace(needle,needle+hold)
 write(p,t)

def aba(stage):
 for v in ['5.0.3','4.1.10']:
  for n in range(4):
   x=fixture(v)
   try:
    x.set('good');config(x,package=True)
    write(x.root/'squeal.config.json',action({'coverage':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'}}))
    before='cold'
    if stage=='recreate':
     x.launch();before,_=answer(x);require(before=='pppp',before)
     write(x.mark,'');marked(x,stage)
    else:
     marked(x,stage)
     th=threading.Thread(target=x.launch);th.start()
    marker='config-before' if stage=='recreate' else stage
    require(sync(x.mark,marker), 'phase not hit '+opt(x.mark))
    moment=opt(x.mark).splitlines();x.set('bad');sleep(.035);x.set('good');write(x.go,'')
    if stage!='recreate':th.join()
    end,s=answer(x,15000);sleep(.3);last=vector(x.status(*tests));trace=opt(x.mark).splitlines();plain=x.plain()
    emit('confirm-ABA',stage=stage,n=n,v=v,op='ABA',hit=True,before=before,moment=moment,end=end,last=last,plain=plain,trace=trace)
    require(end==last==plain=='pppp','ABA mismatch')
   except Exception as e:emit('unfinished',stage=stage,n=n,v=v,error=str(e));traceback.print_exc();raise
   finally:x.close()

def life_config(x):
 config(x,package=True)
 p=x.root/'vitest.config.mjs';t=opt(p)
 t=t.replace("mark('config-enter');","mark('config-enter:'+process.pid+':'+process.env.OPT+':'+Date.now());")
 t=t.replace("mark('config-before');",f"mark('config-before:'+process.pid+':'+process.env.OPT);if(fs.existsSync('{x.home}/pause-config')){{for(let i=0;i<2000&&!fs.existsSync('{x.home}/config-go');i++)await new Promise(r=>setTimeout(r,5));}}")
 write(p,t)
 for f in tests:
  p=x.root/f;t=opt(p)
  t=t.replace("mark('test-start:'+process.env.OPT);", "mark('test-start:'+process.env.OPT+':'+process.pid+':'+Date.now());")
  t=t.replace("mark('test-end')", "mark('test-end:'+process.env.OPT+':'+process.pid+':'+Date.now())")
  t=t.replace('await new Promise(r=>setTimeout(r,280));',f"if(fs.existsSync('{x.home}/hold-run')){{for(let i=0;i<2000&&!fs.existsSync('{x.go}');i++)await new Promise(r=>setTimeout(r,5));}}await new Promise(r=>setTimeout(r,150));")
  write(p,t)

def changed(x,prior):
 for i in range(100):
  s=x.status(*tests)
  if s['selection']['verdict']['revision']>prior:return s
  sleep(.03)
 raise AssertionError('no revision')

def lifecycle(kind):
 for v in ['5.0.3','4.1.10']:
  x=fixture(v)
  try:
   x.set('good');life_config(x);x.launch();initial,s=answer(x);require(initial=='pppp',initial)
   initial_trace=opt(x.mark);oldpid=int([l for l in initial_trace.splitlines() if l.startswith('config-enter:')][-1].split(':')[1])
   write(x.mark,'');write(x.home/'hold-run','');x.source(2)
   require(sync(x.mark,'test-start:good'),opt(x.mark))
   # Wait for the whole old flight, not only its first file.
   for _ in range(200):
    if opt(x.mark).count('test-start:good')==4:break
    sleep(.005)
   started=opt(x.mark).count('test-start:good');require(started==4,opt(x.mark))
   rev=x.status(*tests)['selection']['verdict']['revision'];x.set('bad');during=changed(x,rev)
   samples=[{'vector':vector(during),'selection':during['selection']}]
   require(vector(during)!='pppp','old A shown current for B')
   if kind=='two':
    rev=during['selection']['verdict']['revision'];x.set('bad2');during=changed(x,rev);samples.append({'vector':vector(during),'selection':during['selection']});require(vector(during)!='pppp','old A current for C')
   if kind=='starting':write(x.home/'pause-config','')
   if kind=='dies':
    os.kill(oldpid,signal.SIGKILL)
    write(x.go,'')
   else:write(x.go,'')
   if kind=='starting':
    require(sync(x.mark,'config-before:'),'replacement not started '+opt(x.mark));x.set('good');write(x.home/'config-go','')
   end,s=answer(x,20000);sleep(.4);last=vector(x.status(*tests));trace=opt(x.mark).splitlines();plain=x.plain()
   ends=[l for l in trace if l.startswith('test-end:good')]
   replacement=[l for l in trace if l.startswith('config-enter:')]
   if kind!='dies':
    require(len(ends)==4 if kind!='starting' else len(ends)>=4,'active run cut '+str(trace))
    if replacement:
     require(max(int(l.split(':')[-1]) for l in ends[:4])<=int(replacement[0].split(':')[-1]),'replacement before active run ended '+str(trace))
   emit('confirm-life',case=kind,v=v,initial=initial,end=end,last=last,plain=plain,oldpid=oldpid,samples=samples,trace=trace)
   require(end==last==plain==('pppp' if kind=='starting' else 'ffff'),'final mismatch')
  except Exception as e:emit('unfinished',case=kind,v=v,error=str(e));traceback.print_exc();raise
  finally:x.close()

def two_projects():
 for v in ['5.0.3','4.1.10']:
  x=fixture(v)
  try:
   for f in tests:(x.root/f).unlink()
   write(x.root/'vitest.config.mjs',"export default {test:{projects:['one/vitest.config.mjs','two/vitest.config.mjs']}}")
   paths=[]
   for name in ['one','two']:
    d=x.root/name;d.mkdir();paths.append(name+'/option.test.mjs')
    write(d/'vitest.config.mjs',f"import {{loadEnv}} from 'vite';export default ({{mode}})=>{{const env=loadEnv(mode,new URL('.',import.meta.url).pathname,'');return {{root:new URL('.',import.meta.url).pathname,test:{{name:'{name}',cache:false,include:['*.test.mjs'],env:{{OPT:env.OPT||'good'}}}}}}}}")
    write(d/'option.test.mjs',f"import fs from 'node:fs';import {{it}} from 'vitest';it('v',()=>{{fs.appendFileSync('{x.mark}','{name}:'+process.env.OPT+'\\n');if(process.env.OPT!=='good')throw Error('wrong env '+process.env.OPT)}})")
   write(x.root/'one/.env.local','OPT=good\n');x.launch()
   a=x.wait(*paths,limit=12000);before=a['selection'];write(x.mark,'');write(x.root/'one/.env.local','OPT=bad\n');b=x.wait(*paths,limit=15000);sleep(.3);c=x.status(*paths)
   def states(s):return {f['path']:[f['state'],f.get('verdict'),f.get('result',{})] for f in s['selection']['testFiles']}
   # Plain helper prints only root names, so collect full reporter names here.
   p=x.home/'plain-projects.json';r=x.cmd(str(x.src/'.bin/vitest'),'run','--reporter=json','--outputFile='+str(p));plain=json.loads(p.read_text());plain={str(Path(f['name']).relative_to(x.root)):f['status'] for f in plain['testResults']}
   emit('confirm-projects',v=v,before=before,after=states(b),last=states(c),plain=plain,trace=opt(x.mark).splitlines())
   require(plain=={'one/option.test.mjs':'failed','two/option.test.mjs':'passed'},str(plain))
   for f in c['selection']['testFiles']:require(f['state']=='current' and f['verdict']==('fail' if f['path'].startswith('one/') else 'pass'),str(f))
  except Exception as e:emit('unfinished',case='projects',v=v,error=str(e));traceback.print_exc();raise
  finally:x.close()

if trial.startswith('Q'):aba(trial[1:])
elif trial.startswith('L'):lifecycle(trial[1:])
elif trial=='projects':two_projects()
