import os,subprocess as sp,sys,time,json,shutil,traceback,statistics,sqlite3,random,re
from pathlib import Path as P
sleep=time.sleep; now=time.monotonic
src=P.cwd();bin=src/'rust/target/debug/squeal';side=sys.argv[1];t=P(os.environ['TMPDIR']);tmp=t/side;tmp.mkdir(mode=0o700)
print('PIN',side,sp.check_output(['git','rev-parse','HEAD'],text=True).strip(),sp.check_output([bin,'--version'],text=True).strip())
errs=[]; sentinel='UNPRINTED-LILAC';filename='m.test.mjs'
class Case:
 def __init__(self,n,remote=False,plain=False):
    self.n=n;h=self.h=tmp/n;h.mkdir(mode=0o700);self.r=r=h/'r';r.mkdir();self.env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),GIT_NO_REPLACE_OBJECTS='1');self.cli=[bin];self.prefix=side+' '+n
    self.write('.gitignore','node_modules/\n');self.write('package.json','{"type":"module"}');self.write('squeal.config.json',json.dumps({'checks':[{'name':'suite','runner':'vitest','at':'manual'}],'coverage':{'enabled':False},'complexity':{'enabled':False}}));self.write('vitest.config.mjs',"export default {test:{cache:false,include:['*.test.mjs']}};")
    for here in ([r,h] if remote else [r]):
        (here/'node_modules').mkdir()
        for name in ('vitest','@vitest'):(here/'node_modules'/name).symlink_to((src/'node_modules'/name).resolve(strict=True))
    self.lib('initial');self.write('note','n\n');self.write('new.mjs','export const y=1;')
    body="import {it} from 'vitest';import {x} from './lib.mjs';import fs from 'node:fs';it('orchid',()=>{if(x!==1)throw Error('bad');"
    if not plain:
        body+="fs.readFileSync('.git/config');"
        if not remote: body+="const ref=fs.readFileSync('.git/HEAD','utf8').trim().slice(5);try{fs.readFileSync('.git/'+ref)}catch{}"
    if remote:body+="fs.appendFileSync('"+str(h/'ran')+"',process.cwd()==='"+str(r)+"'?'here ':'away ');"
    self.write(filename,body+'});\n');self.git('init -qb main');self.git('config user.name Reviewer');self.git('config user.email test@example.org');self.git('add .')
    if n!='first':self.git('commit -qm init');self.git('branch side')
    self.db=r/'.git/squeal/store.sqlite'
    if remote:
        self.env['PATH']=str(h)+':'+self.env['PATH'];(h/'branch').write_text('main\n');sh=(src/'rust/crates/squeal-cli/tests/status_wait/remote.rs').read_text().split('const SSH: &str = r#"')[1].split('"#;')[0];(h/'ssh').write_text(sh);(h/'ssh').chmod(0o700);cfg=h/'.config/squeal';cfg.mkdir(parents=True)
        (cfg/'pools.json').write_text(json.dumps({'repositories':{str(r):{'target':'fake','start':'eager','runners':['vitest'],'lanes':'all','planning':'local','environmentMode':'remote-key','whenLost':'not-run','diskCheck':{'enabled':False}}}}))
 def write(self,path,txt):
    x=self.h/'draft';x.write_text(txt);x.replace(self.r/path)
 def git(self,s):return sp.check_output(['git',*s.split()],cwd=self.r,env=self.env,text=True).strip()
 def lib(self,value):self.write('lib.mjs','export const x=1;//'+value+'\n')
 def cfg(self,v='one'):self.git('config probe.private https://example.invalid/'+sentinel+v)
 def run(self,s):
    a=sp.run([*self.cli,*s.split()],cwd=self.r,env=self.env,timeout=44,capture_output=True,text=True);o=a.stdout or a.stderr
    if sentinel in a.stdout+a.stderr:print('LEAK',self.prefix,s)
    return a.returncode,o.replace(sentinel,'<redacted>')
 def show(self,s):
    c,o=self.run(s);print('CMD',self.prefix,s,c,o[:480].replace('\n','|'));return c
 def rows(self,detail=False):
    with sqlite3.connect('file:'+str(self.db)+'?mode=ro',uri=True) as db:
        row=db.execute("select value from meta where key like 'git-moved:%'").fetchall()
        if detail:
            print('DB',self.prefix,'moves',row,'closures',str(db.execute('select path,closure_paths from test_files').fetchall())[:600], 'saved',db.execute("select r.revision,r.recorded_at from results r join checks c on r.check_id=c.id where c.kind='file' order by r.recorded_at desc limit 4").fetchall())
        return row
 def save(self):
    c=self.show('run suite --wait 24000');assert c==0,c;sleep(.4);self.read('saved',delay=0,detail=True)
 def read(self,label,delay=1.65,detail=False):
    sleep(delay);c,o=self.run('status --json '+filename)
    try:
        j=json.loads(o);z=j['selection'];files=z.get('testFiles',[]);f=files[0] if files else {};state=f.get('state');print('STATUS',self.prefix,label,c,j.get('revision'),z.get('result'),state,f.get('reason') or f.get('verdict'),self.rows(detail))
    except Exception:print('BAD',self.prefix,label,c,o[:350]);return
    ct,ot=self.run('status '+filename);cw,ow=self.run('why orchid');cj,oj=self.run('why orchid --json');print('DETAIL',self.prefix,label,ct,cw,cj,'cause',*[('changed since then:' in a) for a in (ot,ow,oj)],'why',next((q for q in ow.splitlines() if q.startswith('Known state:')),ow[:85]))
    if detail:print('TEXT',self.prefix,label,ot[:580].replace('\n','|'),ow[:430].replace('\n','|'))
    return state
 def stop(self):self.show('stop')
def pack(r):
 r.save();before=r.git('rev-parse HEAD');branch=r.git('branch --show-current');r.git('pack-refs --all');print('PACK',r.prefix,branch,r.git('branch --show-current'),before,r.git('rev-parse HEAD'),(r.r/'.git/refs/heads/main').exists());r.read('packed',detail=True);r.lib('after-pack');r.read('packed+import',detail=True)
def check(r,label,files=filename,wait=1.65):
 sleep(wait);j,d=r.run('status --json '+files);c,text=r.run('status '+files);print('PLAIN',r.prefix,label,c,text[:3000].replace('\n','|'))
 try:
    data=json.loads(d);z=data['selection'];items=z['testFiles'];print('JSON',r.prefix,label,j,sorted(data),sorted(z),[(k,sorted(v)) for k,v in enumerate(items[:1])]);print('STATES',r.prefix,label,j,[(f['path'],f['state'],f.get('verdict'),f.get('reason')) for f in items]);
    report.append([r.n,label,j,c,sorted(data),sorted(z),[{k:v for k,v in f.items() if k!='reason'} for f in items]])
 except Exception:print('BADJSON',r.prefix,label,d[:350]);raise

def packed(r):
 pack(r);check(r,'import',wait=0);r.git('commit --allow-empty -qm after');check(r,'real-commit');r.cfg();check(r,'settings')
def moved(r):
 r.save();old=r.r/'.git';dest=r.h/'moved';pointer=r.h/'pointer';pointer.write_text('gitdir: '+str(dest)+'\n');old.rename(dest);pointer.rename(old);r.db=dest/'squeal/store.sqlite';print('MOVED',r.prefix,r.git('rev-parse HEAD'));check(r,'pointer');print('AFTER',r.prefix,r.rows())
def onlyhead(r):
 r.write(filename,(r.r/filename).read_text().replace("fs.readFileSync('.git/config');",''))
def table(r):
 onlyhead(r);r.save();r.git('refs migrate --ref-format=reftable');print('FORMAT',r.prefix,r.git('rev-parse --show-ref-format'),(r.r/'.git/HEAD').read_text().strip());check(r,'migrated');r.git('commit --allow-empty -qm after');check(r,'after');print('AFTER',r.prefix,r.rows())
def first(r):
 r.save();r.git('commit -qm first');check(r,'first');print('AFTER',r.prefix,r.rows())
def detached(r):
 r.write(filename,"import {it} from 'vitest';import fs from 'node:fs';it('orchid',()=>{fs.readFileSync('.git/HEAD');});");r.git("commit -qam test");r.git("branch -f side");r.write("main.txt","on main");r.git("add main.txt")
 r.git('commit --allow-empty -qm main');r.git('switch -q side');r.write('side.txt','on side');r.git('add side.txt');r.git('commit -qm other');r.git('switch --detach -q');r.save();before=r.git('rev-parse HEAD');r.git('rebase --onto main HEAD~1 HEAD');print('REBASE',r.prefix,before,r.git('rev-parse HEAD'),repr(r.git('branch --show-current')));check(r,'detached');print('AFTER',r.prefix,r.rows())
def switched(r):
 r.git('commit --allow-empty -qm next');r.save();r.git('switch -q side');check(r,'branch');print('AFTER',r.prefix,r.rows())
def group(r):
 paths={'a':['lib'],'b':['lib'],'c':['k'],'d':['k','lib'],'e':['k','lib'],'f':['a','b','c','d'],'g':['a','b','c','e'],'h':['a','b','c','d'],'i':['none'],'j':['z.mjs, zz'],'k':['z','zz'],'l':['z; its last run1'],'n':['z; its last run2']};files=' '.join(k+'.test.mjs' for k in paths)+' '+filename
 for key,v in paths.items():
    r.write(key+'.test.mjs',"import {it} from 'vitest';import fs from 'node:fs';it('"+key+"',()=>{"+''.join("fs.readFileSync('./"+p+".mjs');" for p in v)+"});")
    for name in v:
        if name!='lib':r.write(name+'.mjs','export default 1;')
 r.save();check(r,'before',files,0)
 for name in sorted(set(sum(paths.values(),[])) - {'none','lib'}):r.write(name+'.mjs','export default 2;')
 r.lib('together');check(r,'group',files);r.cfg();check(r,'more',files)
report=[]
for fn in [detached]:
 r=Case(fn.__name__)
 try:fn(r)
 except Exception:errs.append(fn.__name__);traceback.print_exc()
 finally:r.stop()
print('ERRORS',side,errs)
if side=='head':(t/'report').write_text(json.dumps(report))
else:
 other=json.loads((t/'report').read_text());print('COMPARE',len(other),len(report));
 for a,b in zip(other,report):print('MATCH',a[:4],b[:4],a==b,[(x,y) for x,y in zip(a,b) if x!=y].__str__()[:300])
