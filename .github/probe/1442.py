import json,os,sqlite3,sys,subprocess as sp,time,tempfile,statistics as stats,traceback
from pathlib import Path
if sys.argv[1]=='cost':
 print('''
#[test]
fn review_cost() {
    let t = Scratch::new("review-cost");
    t.write(".gitignore", "out/\\n");
    t.write("a.test.mjs", "import test from 'node:test'; test('a',()=>{});");
    fs::create_dir(t.0.join("repo/out")).unwrap();
    let files: Vec<_> = (0..3500).map(|i|format!("out/x{i}")).collect();
    for file in &files { t.write(file,"1"); }
    let evidence = object! {"observed"=>array![object!{"testFile"=>object!{"project"=>"app","path"=>"a.test.mjs"},"paths"=>files,"directories"=>array![]}]};
    let mut seed = Seed { observed:Some(evidence), ..Seed::default() };
    let folders = listed(&t, &mut seed);
    let n=seed.rows.iter().filter(|(p,_)|p.starts_with(b"out/")).count();
    println!("restored {n} ignored paths"); assert_eq!(n,3500);
    let mut e = WorktreeEngine::start(t.reg(),copy(&seed),0).unwrap();
    e.made_with(None,folders);
    let first=Instant::now();assert_eq!(look_standing(&mut e,0),(false,true));println!("first {:?}",first.elapsed());
    let mut now=0;
    for phase in ["before", "after"] {
        if phase=="after" {
            until(|| {
                e.step(now,1_000+now as i64).unwrap();
                if let Some((token,write))=e.pending(){
                    let listed=matches!(write,Write::Inventory(_));
                    e.ack(token).unwrap(); return listed;
                }
                false
            });
        }
        let mut times=vec![];
        for _ in 0..21 {
            now+=10; let start=Instant::now(); e.reconcile();
            assert!(!look(&mut e,now));times.push(start.elapsed().as_micros());
        }
        times.sort();println!("LOOK {phase} us {times:?} median {}",times[10]);
    }
    e.shutdown().unwrap();
}
''');sys.exit()
cli=Path('rust/target/debug/squeal').resolve()
host=Path('plugins/claude-code/dist/cli/squeal.mjs').resolve()
vitest=Path('node_modules/vitest').resolve(strict=True)
label=sys.argv[1];t0=time.monotonic()
def log(*args):print('SC',label,round(time.monotonic()-t0,3),*args,flush=True)
def scene(kind,n=1):
 home=Path(tempfile.mkdtemp(dir=os.environ['TMPDIR']));repo=home/'repo';repo.mkdir()
 (repo/'node_modules').mkdir();(repo/'node_modules/vitest').symlink_to(vitest)
 hold=home/'hold';seen=home/'seen';db=repo/'.git/squeal/store.sqlite';test='a.test.mjs';runs=home/'runs'
 # Hold Vitest config itself rather than the handshake. No change to the files between launches.
 env=dict(PATH=os.environ['PATH'],HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home),SQUEAL_RUNNER_HOST=str(host),GIT_NO_REPLACE_OBJECTS='1')
 def put(name,data): (repo/name).write_text(data)
 put('.gitignore','node_modules/\nout/\n'); (repo/'out').mkdir()
 for i in range(n): put('out/f'+str(i),'1')
 inp=repo/'out/f0';put('package.json','{"type":"module","private":true}');put('package-lock.json','{"lockfileVersion":3}')
 put('squeal.config.json',json.dumps({'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'lint':{'enabled':False},'complexity':{'enabled':False}}))
 put('vitest.config.mjs',f'''import fs from 'node:fs'; if(fs.existsSync('{hold}'))fs.writeFileSync('{seen}','1');
while(fs.existsSync('{hold}')) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,20);
export default {{test:{{cache:false,maxWorkers:2,include:['*.test.mjs']}}}};''')
 prefix="import {it} from 'vitest';import fs from 'node:fs';"
 put(test,prefix+f"it('reads',()=>{{fs.appendFileSync('{runs}','a');for(let i=0;i<{n};i++)if(fs.readFileSync('out/f'+i,'utf8')!=='1')throw Error('wrong content')}});")
 put('b.test.mjs',prefix+f"it('other',()=>{{fs.appendFileSync('{runs}','b')}});")
 def run(*a,body='',show=True):
    t=time.monotonic();p=sp.run([cli,*a],cwd=repo,env=env,input=body,text=True,capture_output=True,timeout=50)
    ms=round((time.monotonic()-t)*1000,2)
    if show:log(kind,' '.join(a),p.returncode,ms,p.stdout[:610].replace('\n',' | '),p.stderr[:120])
    return p.returncode,ms
 def sql(q):
    d=sqlite3.connect('file:'+str(db)+'?mode=ro',uri=True);rows=d.execute(q).fetchall();d.close();return rows
 def snap(when):
    log(kind,when,'markers',sql("select key from meta where key glob 'dev.withdrawn.*' or key glob 'dev.ledger.*.unlooked'"),'raw',sql('select distinct test_path,validity,outcome from known_states join checks on check_id=id order by 1,2'),'keys',sql('select path,substr(key,1,7) from test_file_keys order by 1'),'ledger',sql("select count(*) from file_hashes where path like 'out/%'"),'runs',runs.read_text() if runs.exists() else '-')
 def hook(name,ev):
    return run('hook','codex',name,body=json.dumps({'cwd':'.','hook_event_name':ev,'session_id':'review','source':'startup'}))
 def sample(when):
    values=[run('status',test,show=False) for _ in range(13)]
    log(kind,'TIMING',when,'status ms',values,'median',stats.median(x[1] for x in values))
 for args in (['init','-q'],['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed']):sp.run(['git',*args],cwd=repo,env=env,check=True)
 try:
    run('start');assert run('status','--wait','30000',test,'b.test.mjs')[0]==0
    time.sleep(.65);snap('seed');assert run('stop')[0]==0;time.sleep(.32)
    hold.touch()
    if kind=='offline':inp.write_text('2')
    run('start');by=time.monotonic()+7
    while not seen.exists() and time.monotonic()<by:time.sleep(.03)
    log(kind,'held',seen.exists());time.sleep(.45);snap('first')
    if kind=='write': inp.write_text('2')
    if kind=='remove':inp.unlink()
    if kind=='replace' or kind=='sameReplace':
        tmp=home/'new';tmp.write_text('2' if kind=='replace' else '1');tmp.replace(inp)
    if kind=='same':inp.write_text('1')
    if kind=='touch':inp.touch()
    time.sleep(.25);snap('early');run('status');run('status',test);hook('session-start','SessionStart');snap('start-hook')
    run('status','--wait','450',test);run('run','--all','--wait','450');hook('post-tool-use','PostToolUse');snap('waits')
    if n>1:sample('held')
    time.sleep(1.2);run('status');run('status',test);snap('before-open')
    asking=[sp.Popen([cli,*a],cwd=repo,env=env,text=True,stdout=sp.PIPE,stderr=sp.PIPE) for a in [('status','--wait','30000',test),('run','--all','--wait','30000')]]
    time.sleep(.5);log(kind,'before release', [p.poll() for p in asking]);hold.rename(home/'open')
    for p in asking:
        out,err=p.communicate(timeout=36);log(kind,'across',p.args[1],p.returncode,out[:420].replace('\n',' | '),err[:120])
    run('status','--wait','18000',test);run('status','--wait','18000','b.test.mjs');snap('after');hook('post-tool-use','PostToolUse');hook('post-tool-use','PostToolUse')
    if n>1:sample('ready')
 finally:
    if hold.exists():hold.rename(home/'open')
    run('stop')
bad=[]
for kind in ['write','same','replace','remove','touch','sameReplace','offline','noedit','large']:
 try:scene(kind,3500 if kind=='large' else 1)
 except Exception:traceback.print_exc();bad.append(kind)
log('INCOMPLETE',bad)
if bad:sys.exit(1)
