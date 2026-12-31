import shutil,os,subprocess as sp,sqlite3,statistics,hashlib,json,sys
from pathlib import Path as P
T=P(os.environ['TMPDIR']);os.umask(0o077)
schema=(P.cwd()/'test/contracts/store/schema.sql').read_text().split('-- database: store.sqlite')[1].split('-- database:')[0]
env=dict(HOME=str(T),PATH=os.environ['PATH'],LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',TMPDIR=str(T),XDG_RUNTIME_DIR=str(T),SQUEAL_TEST_NOW_MS='500')
def run(root,*a):return sp.run(a,cwd=root,env=env,capture_output=True,text=True,timeout=110)
def init(k):
 r=T/k;r.mkdir();run(r,'git','init','-q');d=r/'.git/squeal';d.mkdir();(r/'squeal.config.json').write_text('{"complexity":{"enabled":true,"threshold":1},"coverage":{"enabled":false}}');w=hashlib.sha256(str(r.resolve()).encode()).hexdigest()[:16]
 c=sqlite3.connect(d/'store.sqlite');c.executescript(schema);c.execute('INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES(?,?,?,1,1)',(w,str(r),str(r/'.git')));c.execute("INSERT INTO revisions VALUES(?,7,2,NULL,0,'edit','[]')",(w,));c.commit();c.close();return r
def rows(path):
 db=sqlite3.connect(path);d={}
 for name, in db.execute("select name from sqlite_master where type='table' order by name"):
  h=hashlib.sha256();n=0
  for row in db.execute('select * from '+name+' order by 1,2'):
   h.update(repr(row).encode()+b'\n');n+=1
  d[name]=(n,h.hexdigest())
 print('stored',[(n,c,x[:10]) for n,(c,x) in d.items() if c]);print('states',db.execute('select path,qualified_name,outcome,value from states join checks on check_id=id order by 1,2 limit 6').fetchall());print('counts',db.execute('select language,counter_version,count(*) from counts group by 1,2 order by 1,2').fetchall());db.close();return d
def inspect(r,k,side):
 p=run(r,T/('pass-'+side),k);print('CASE',side,k,p.returncode,p.stdout.strip(),p.stderr[-260:]);p.check_returncode();d=r/'.git/squeal/code.sqlite';res=rows(d);res['answer']=p.stdout
 shutil.copyfile(T/('cli-'+side),T/'squeal'); (T/'squeal').chmod(0o700)
 for a in [('checks',),('code','--json'),('code','one.ts','--json')]:
  p=run(r,T/'squeal',*a);res[str(a)]=(p.returncode,p.stdout,p.stderr);print('CLI',a,p.returncode,len(p.stdout),hashlib.sha256(p.stdout.encode()).hexdigest()[:10],p.stdout[:165].replace('\n',' '),p.stderr[:120]);
  if k in ['all','languages','plant'] and a[0]=='code':print('CODE',p.stdout[:1200].replace('\n',' '))
 d.rename(d.with_name(side+'-'+k+'.sqlite'));return res
def compare(k):
 r=init(k);a=inspect(r,k,'base');b=inspect(r,k,'head');diff=lambda a,b:[n for n in a if a[n]!=b[n]];print('DELTA',k,diff(a,b));
 if k=='languages':print('PLANT',diff(a,inspect(r,'plant','head')))
for k in 'none some all languages old bad unrelated big empty rounds other'.split():compare(k)
for k in ['large','tiny-long','tiny-short','tiny-mid']:
 r=init(k);data={'head':[],'base':[]};d=r/'.git/squeal/code.sqlite'
 for i in range(5):
  for side in ['head','base'][::(-1)**i]:
   p=run(r,T/('pass-'+side),k);print('MEASURE',k,i,side,p.stdout.strip(),p.stderr[-260:]);p.check_returncode();data[side].append(list(map(float,p.stdout.split('TIMING ')[1].split())));d.unlink()
 med={side:list(map(statistics.median,zip(*samples))) for side,samples in data.items()};print('MEDIAN',k,med,'delta',med['head'][2]-med['base'][2])
