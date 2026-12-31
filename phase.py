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
 p=Project(tag,'transaction');setup(p);p.seed();p.gated()
 # Slow the first new INSERT before the actual INSERT or its ON CONFLICT UPDATE. Hold the WAL reader open throughout.
 conn=sqlite3.connect(p.db,timeout=.15,isolation_level=None)
 conn.executescript('''create table slow(x BLOB);create trigger delay before insert on meta when new.key glob 'dev.ledger.*.folders' begin
 INSERT INTO slow VALUES(zeroblob(16777216));
 SELECT max(i) FROM (WITH RECURSIVE seq(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM seq WHERE i<90000000) SELECT i FROM seq); end;'''.replace('folders','folders' if tag=='head' else 'installs'))
 wal=Path(str(p.db)+'-wal');initial=wal.stat().st_size
 p.close();sleep(2.0);size=wal.stat().st_size
 try:conn.execute('BEGIN IMMEDIATE');conn.execute('ROLLBACK');locked=False
 except sqlite3.OperationalError as e:locked=str(e)
 log(p.case,tag,'at note',initial,size,locked);p.snap('in flight');kill(p);p.snap('after kill')
 log(p.case,tag,'rollback',conn.execute('select count(*) from slow').fetchall(),conn.execute('pragma integrity_check').fetchall());conn.execute('drop trigger delay');conn.execute('drop table slow');conn.close(); moved(p)

def partial(tag):
 p=Project(tag,'partial');setup(p)
 for i in range(225):(p.root/f't{i}.test.mjs').write_text("import {test} from 'vitest';test('b',()=>{});")
 p.commit();p.run('start');p.wait();sleep(.5);p.run('stop');p.hold.touch();p.run('start');
 def snapshot(label):log(p.case,tag,label,p.sql('select revision,count(*),count(key) from test_file_keys group by 1'),p.sql("select key,value from meta where key like 'refined.%' or key glob 'dev.ledger.*.folders' or key glob 'dev.ledger.*.listed'"),p.sql('select max(number) from revisions'),p.sql('select validity,outcome from known_states'),p.sql('select count(*) from runs'))
 snapshot('initial');mark=p.home/'read'; body="fs.writeFileSync("+json.dumps(str(mark))+",'read');await new Promise(r=>setTimeout(r,3700));"
 src=code().replace("'names',()=>","'names',async()=>").replace('if(names!==',body+'if(names!==')
 (p.root/file).write_text(src); sleep(.38);p.close();sleep(.83);snapshot('edited');sleep(1.35);snapshot('running');log(p.case,tag,'test entered',mark.exists());kill(p);snapshot('killed');(p.root/'out/late').touch();p.hold.touch();p.run('start');snapshot('first');p.run('status',file);p.run('why','names');p.close();p.wait();snapshot('released');p.run('stop')
def ci(tag,tracked=False):
 p=Project(tag,'import'+str(tracked));setup(p);part=str(p.home/'parts');out=p.home/'ci.gz';p.env['SQUEAL_CI_DIST']=str(W/'plugins/claude-code/dist');p.env['CI']='true'
 if tracked:p.git('add','-f','out/one');p.commit()
 sleep(2.1);p.run('ci','record','--out',part,'--','node',str(vitest/'vitest.mjs'),'run');p.run('ci','export','--parts',part,'--out',str(out));del p.env['CI']
 if not out.exists():return
 data=json.loads(gzip.open(out,'rt').read());log(p.case,tag,data['environments'],data['testFiles'],data['results'])
 p.run('start');sleep(1.4);p.snap('before import');p.run('import',str(out));sleep(1.7);p.run('status',file);p.snap('after import');p.run('stop');moved(p);p.run('ci','select','--base','HEAD','--export',str(out),'--format','json','--match-runner-env')
for test in [cut,partial,ci,lambda tag: ci(tag,True)]:
 for tag in ['base','head']:
  try:test(tag)
  except Exception as e:log(test.__name__,tag,'probe error',traceback.format_exc())
