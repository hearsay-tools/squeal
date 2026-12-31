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
        body+="fs.readFileSync('.git/HEAD');" if remote else "fs.readFileSync('.git/config');"
        if not remote: body+="const ref=fs.readFileSync('.git/HEAD','utf8').trim().slice(5);try{fs.readFileSync('.git/'+ref)}catch{}"
    if remote:body+="fs.appendFileSync('"+str(h/'ran')+"',process.cwd()==='"+str(r)+"'?'here ':'away ');"
    self.write(filename,body+'});\n');self.git('init -qb main');self.git('config user.name Reviewer');self.git('config user.email test@example.org');self.git('add .');self.git('commit -qm init');self.git('branch side');self.db=r/'.git/squeal/store.sqlite'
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
def local(r):
 r.save();r.cfg();r.read('config',detail=True);r.lib('plus');r.read('config+import');r.save();r.lib('again');r.read('import');r.save();r.git('switch -q side');r.read('branch',detail=True);r.save();r.git('commit -q --allow-empty -m bump');r.read('commit',detail=True);r.save()
 r.git('worktree add -q ../w main');r.git('-C ../w commit -q --allow-empty -m elsewhere');r.read('unrelated-commit');r.git('commit -qam lib');r.save();r.git('rebase main');r.read('rebase',detail=True);r.save();r.git('switch -qc topic');r.git('commit -q --allow-empty -m mixed');r.cfg('two');r.lib('mixed');r.read('four',detail=True);r.save();r.lib('final');r.read('fresh-import');r.stop();r.read('stopped',0,True);r.cfg('offline');r.read('offline',0);r.show('start');r.read('restarted',2,True)
def pack(r):
 r.save();before=r.git('rev-parse HEAD');branch=r.git('branch --show-current');r.git('pack-refs --all');print('PACK',r.prefix,branch,r.git('branch --show-current'),before,r.git('rev-parse HEAD'),(r.r/'.git/refs/heads/main').exists());r.read('packed',detail=True);r.lib('after-pack');r.read('packed+import',detail=True)
def away(r):
 r.save();r.cfg();r.read('owncfg',detail=True);r.git('switch -q side');r.read('remote-branch',detail=True);r.lib('away');r.read('away-import',detail=True);print('AWAY',r.prefix,(r.h/'ran').read_text())
def back(r):
 r.save();r.cfg();r.read('before');r.stop();orig=r.rows()
 for name,cmd in [('262',[t/'old']),('stable',['node','--disable-warning=ExperimentalWarning',t/'stable/plugins/claude-code/dist/cli/squeal.mjs']),('new',[bin])]:
    r.cli=cmd;r.env.pop('SQUEAL_RUNNER_HOST',None)
    if name=='262':r.env['SQUEAL_RUNNER_HOST']=str(t/'beta/plugins/claude-code/dist/cli/squeal.mjs')
    sleep(1.0);r.prefix=side+' rollback'+name;r.show('--version');r.show('start');r.read('prior',delay=1);r.lib(name);r.show('run suite --wait 18000');r.read('oldwrite',delay=.4);r.stop();print('ROLLBACK',name,'same-row',orig==r.rows())
def idle(r):
 r.save();r.cfg('first');r.read('seed');row=r.rows();sleep(2);print('IDLE',r.prefix,sum(r.rows()!=row for _ in range(10)));r.write('note','other');r.read('unrelated-file');r.cfg('second');r.read('second')
def cost(r):
 r.save();log=t/'writer';lines=lambda:log.read_text().splitlines() if log.exists() else []
 print('BEFORE',r.prefix,len(lines()));r.cfg('zero');r.read('zero',delay=1);a=r.rows();b=len(lines())
 for i in range(20):r.run('status --json '+filename);sleep(.14)
 print('QUIET',r.prefix,b,len(lines()),r.rows()==a);r.write('note','non-input');sleep(1.3);print('NOTGIT',r.prefix,len(lines()))
 for i in range(30):
    was=r.rows();r.cfg(str(i));start=now();r.run('status --json '+filename)
    while now()-start<1.5:
        sleep(.1)
        if r.rows()!=was:break
        r.run('status --json '+filename)
    print('MOVE',i,round(now()-start,3),len(lines()))
 print('WRITES',r.prefix,lines())
def down(r):
 r.save();r.stop();r.cfg('sleep');r.lib('sleep');r.read('after-stop',delay=.4,detail=True);r.show('start');r.read('returned',delay=2,detail=True)
def other(r):
 r.save();r.git('worktree add -q ../w side');orig=r.r;w=r.h/'w';r.r=w;(w/'node_modules').symlink_to(orig/'node_modules');r.write(filename,"import {it} from 'vitest';import {y} from './new.mjs';it('orchid',()=>{if(y!==1)throw Error('bad')});\n");r.show('run suite --wait 20000');r.read('linked',delay=.6,detail=True);r.r=orig;r.write('new.mjs','export const y=2;');r.read('new-unread',detail=True);r.lib('change');r.read('old-read',detail=True)
for fn in ([away,down,other,back] if side in ['base','head'] else [cost]):
 r=Case(fn.__name__,fn==away,fn==idle)
 try:fn(r)
 except Exception:errs.append(fn.__name__);traceback.print_exc()
 finally:r.stop()
print('ERRORS',side,errs)
