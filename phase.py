from review1272 import *
def setup(p):
 for name in ['out','other']:
  d=p.root/name; d.mkdir();(d/'one').touch()
def kill(p):
 procs=[]
 for proc in Path('/proc').glob('[0-9]*'):
  try:
   if proc.joinpath('exe').readlink()!=T/'bin'/p.tag:continue
   args=proc.joinpath('cmdline').read_bytes().split(b'\0');log(p.case,'daemon',proc.name,str(args))
   if str(p.home/'p/.git').encode() in args:procs.append(proc)
  except OSError:pass
 assert len(procs)==1
 os.kill(int(procs[0].name),signal.SIGKILL);sleep(.3);log(p.case,'killed',procs[0].name,not (procs[0]/'exe').exists())
def show_export(p):
 dest=p.home/'after.gz';p.run('export','--out',str(dest))
 if dest.exists():
  bundle=json.loads(gzip.open(dest,'rt').read());log(p.case,p.tag,'actual export',bundle['testFiles'][:1],bundle['results'][:2])
def moved(p,which='out'):
 (p.root/which/'late').touch();log(p.case,p.tag,'names',os.listdir(p.root/which),p.git('status','--porcelain'))
 try:
  p.gated(); show_export(p);p.run('status',file);p.run('why','names');p.wait(160);p.snap('held')
 finally:p.finish()

def cut(tag):
 p=Project(tag,'transaction');setup(p);p.seed()
 # Slow the first new INSERT before the actual INSERT or its ON CONFLICT UPDATE. Hold the WAL reader open throughout.
 conn=sqlite3.connect(p.db,timeout=.15,isolation_level=None)
 conn.executescript('''create table slow(x BLOB);create trigger delay before insert on meta when new.key glob 'dev.ledger.*.folders' begin
 INSERT INTO slow VALUES(zeroblob(16777216));
 SELECT max(i) FROM (WITH RECURSIVE seq(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM seq WHERE i<90000000) SELECT i FROM seq); end;''')
 wal=Path(str(p.db)+'-wal');initial=wal.stat().st_size
 p.run('start');sleep(2.0);size=wal.stat().st_size
 try:conn.execute('BEGIN IMMEDIATE');conn.execute('ROLLBACK');locked=False
 except sqlite3.OperationalError as e:locked=str(e)
 log(p.case,tag,'at note',initial,size,locked);p.snap('in flight');kill(p);p.snap('after kill')
 log(p.case,tag,'rollback',conn.execute('select count(*) from slow').fetchall(),conn.execute('pragma integrity_check').fetchall());conn.execute('drop trigger delay');conn.close(); moved(p)

def single(tag):
 p=Project(tag,'new read');setup(p);p.seed(); p.run('start');p.wait();sleep(.4);p.snap('before')
 (p.root/file).write_text(code('other'));p.wait();sleep(.4);p.snap('after run');kill(p);moved(p,'other')

def midrun(tag):
 p=Project(tag,'during run');setup(p);p.seed();p.run('start');p.wait();sleep(.4)
 # This fixture signals once the new read has happened but the runner has not answered.
 mark=p.home/'read'; body="fs.writeFileSync("+json.dumps(str(mark))+",'read');await new Promise(r=>setTimeout(r,14000));"
 src=code('other').replace("'names',()=>","'names',async()=>").replace('if(names!==',body+'if(names!==')
 (p.root/file).write_text(src); sleep(2.4);log(p.case,tag,'read',mark.exists());p.snap('new read');kill(p);(p.root/'other/late').touch()
 p.gated();show_export(p);p.run('status',file);p.close();p.run('stop')

def partial(tag):
 p=Project(tag,'partial');setup(p)
 for i in range(225):(p.root/f't{i}.test.mjs').write_text("import {test} from 'vitest';test('b',()=>{});")
 p.commit();p.seed();p.gated();(p.root/file).write_text(code()+'\n// edit as runner starts\n');sleep(.3);p.close()
 # Constrain the following listing with a trigger after the first part, if needed.
 sleep(1.05);p.snap('edited');log(p.case,tag,'number of keys after edit',p.sql('select revision,count(*),count(key) from test_file_keys group by 1'),p.sql("select key,value from meta where key like 'refined.%' or key glob 'dev.ledger.*.listed'"));kill(p);moved(p)

def peers(tag):
 p=Project(tag,'peers',code().replace('names!=="one"',"names.includes('late')")); setup(p);a=p.root;b=p.home/'b';p.git('worktree','add','--detach','-q',str(b));p.root=b;p.deps();setup(p);(b/'out/extra').touch()
 for r in [a,b]:p.root=r;p.run('start');p.wait();sleep(.5);p.snap('seed')
 for r in [b,a]:p.root=r;p.run('stop')
 (a/'out/late').touch();p.root=b;p.gated();p.root=a;p.gated();p.run('status',file);p.snap('changed');p.root=b;p.run('status',file);p.snap('unchanged');p.close()
 for r in [a,b]:p.root=r;p.wait();p.run('stop')

def ci(tag):
 p=Project(tag,'import');setup(p);part=str(p.home/'parts');out=p.home/'ci.gz';p.env['SQUEAL_CI_DIST']=str(W/'plugins/claude-code/dist');sleep(2.1)
 p.run('ci','record','--out',part,'--','node',str(vitest/'vitest.mjs'),'run');p.run('ci','export','--parts',part,'--out',str(out));
 if out.exists():
  data=json.loads(gzip.open(out,'rt').read());log('ci',tag,data['testFiles'],data['results'])
 p.run('start');sleep(1.4);p.snap('before import');p.run('import',str(out));sleep(1.7);p.run('status',file);p.snap('after import');p.run('stop');moved(p)

def old(tag):
 p=Project('base','without note');setup(p);p.seed();p.tag=tag;moved(p)
for test in [cut,midrun,partial,single,peers,ci,old]:
 for tag in ['base','head']:
  try:test(tag)
  except Exception as e:log(test.__name__,tag,'probe error',traceback.format_exc())
