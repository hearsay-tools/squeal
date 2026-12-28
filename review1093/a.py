import sys, subprocess as sp, json, os, time, tempfile, sqlite3, statistics, collections, traceback, concurrent.futures as cf
from pathlib import Path
if sys.argv[1]=='patch':
    def inject(file,at,extra):
        path=Path('crates/squeal-daemon/src/'+file+'.rs'); src=path.read_text(); assert src.count(at)==1,at
        path.write_text(src.replace(at,extra+'\n'+at))
    inject('service/mod','    let mut last = [0; 3];',r'''
    let mode=std::env::var("REVIEW").unwrap_or_default();
    if let Some(dir)=std::env::var_os("REVIEW_TMP") {
        std::fs::write(std::path::Path::new(&dir).join("ready"),"1").unwrap();
    }
    if mode=="harmless" || mode=="later" {
        let _=std::thread::spawn(|| {let _=std::panic::catch_unwind(||panic!("review:ignored"));}).join();
    }
    ''')
    inject('service/mod','        if server.finished() || server.lifecycle() == Lifecycle::Stopping {',r'''
        if mode=="main" {
            let _guard=service.registry.lock().unwrap();
            panic!("review:main failure reading /srv/first Canary1093/data");
        }
        if mode=="later" {return Err(std::io::Error::other("review:independent error"));}
    ''')
    inject('registration/drive','            // Checkpoint selection still needs the acknowledged closure walks.',r'''
            let mode=std::env::var("REVIEW").unwrap_or_default();
            if mode=="two" || mode=="engine" {
                if mode=="two" {
                    static B: std::sync::OnceLock<std::sync::Barrier>=std::sync::OnceLock::new();
                    B.get_or_init(|| std::sync::Barrier::new(2)).wait();
                }
                panic!("review:engine {} Err(\"/srv/first Canary1093/x\")",self.id);
            }
    ''')
    inject('journal/mod','            Ok((id, owed, unlooked, installs))',r'''
            if std::env::var("REVIEW").as_deref()==Ok("write") {
                tx.execute_batch("CREATE TABLE review_rollback(n INTEGER)")?;
                panic!(r#"review:write {{"path":"C:\\Users\\Canary1093\\code"}}"#);
            }
    ''')
    sys.exit()
now=time.monotonic

def run(case):
    side,mode,n=case
    with tempfile.TemporaryDirectory(dir='/tmp') as tmp:
        t=Path(tmp); root=t/'repo'; root.mkdir(); git=root/'.git'; logs=git/'squeal/logs'; db=git/'squeal/store.sqlite'
        env=dict(HOME=tmp,XDG_RUNTIME_DIR=tmp,TMPDIR=tmp,PATH=os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1')
        exe=str(Path('target/debug/review-'+side).resolve())
        def cmd(*args,at=root,check=True,stdin=None):
            p=sp.run(args,env=env,cwd=at,timeout=12,capture_output=True,text=True,input=stdin)
            if check and p.returncode: raise RuntimeError([args,p.returncode,p.stdout[-300:],p.stderr[-300:]])
            return p
        cmd('git','init','-q'); (root/'squeal.config.json').write_text('{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}'); (root/'x.test.mjs').write_text("import test from 'node:test'; test('pass',()=>{});")
        cmd('git','add','.'); cmd('git','-c','user.name=T','-c','user.email=t@example.org','commit','-qm','init')
        roots=[root]
        if mode=='two':
            roots.append(t/'peer');cmd('git','worktree','add','-q',str(roots[1]))
        for r in roots:(r/'node_modules').mkdir()
        err=t/'err'
        start=now()
        with err.open('w') as f:
            child=sp.Popen([exe,'--serve-live',str(git)],env=dict(env,REVIEW=mode,REVIEW_TMP=tmp),cwd=root,stdout=sp.DEVNULL,stderr=f)
        try:
            while not (t/'ready').exists():
                if child.poll()!=None or now()-start>10: raise RuntimeError(['no ready',child.poll(),err.read_text()[-800:]])
                time.sleep(.005)
            if mode not in ('main','later'):
                for r in roots:cmd(exe,'daemon',str(r),at=r)
            if mode in ('stop','harmless'):
                time.sleep(.1); start=now();cmd(exe,'stop')
            ret=child.wait(timeout=80 if mode in ('engine','two','write') else 12)
            ended=now()
            lines=[(p.name,l.split(' squeal daemon: ')[-1]) for p in sorted(logs.glob('*.log')) for l in p.read_text().splitlines() if 'panicked' in l or 'ended with an error' in l]
            with sqlite3.connect('file:'+str(db)+'?mode=ro',uri=True) as con:
                check=con.execute('pragma quick_check').fetchone()[0]
                marker=con.execute("select count(*) from sqlite_master where name='review_rollback'").fetchone()[0]
            con.close()
            hooks=[]
            if mode in ('main','engine','write','two'):
                for r in roots:
                    payload=dict(cwd='.',session_id='recover'+r.name,hook_event_name='SessionStart',source='startup')
                    began=now(); h=cmd(exe,'hook','claude-code','session-start',at=r,stdin=json.dumps(payload),check=False)
                    hooks.append([h.returncode,round((now()-began)*1000,1),len(h.stdout),h.stdout[:99],h.stderr[:100]])
                for r in roots:cmd(exe,'stop',at=r,check=False)
            stderr=err.read_text(); actual=stderr.count('review:'); expected={'main':1,'engine':1,'two':2,'write':1,'harmless':1,'stop':0,'later':1}[mode]
            result=dict(case=case,exit=ret,elapsed=round((ended-start)*1000,1),stderr=actual,logs=lines,check=check,rollback_marker=marker,hooks=hooks)
            if expected!=actual:result['error']=stderr[-500:]
            return result
        finally:
            if child.poll()==None:
                child.terminate(); child.wait(timeout=4)

def safe(case):
    try: v=run(case)
    except Exception as e:v=dict(case=case,error=repr(e),trace=traceback.format_exc()[-300:])
    print('A',json.dumps(v,ensure_ascii=False));return v
modes=['main','stop','harmless','later'] if sys.argv[1]=='short' else ['engine','write','two']
results=[]
for mode in modes:
    cases=[(side,mode,n) for n in range(1, (2 if mode=='later' else 11)) for side in (('base','head') if n%2 else ('head','base'))]
    if mode in ('engine','write','two'):
        # 60 s empty-clone idle timer; offset paired launches rather than changing the timer.
        with cf.ThreadPoolExecutor(max_workers=10) as pool:
            fs=[]
            for case in cases:
                fs.append(pool.submit(safe,case)); time.sleep(.45)
            results.extend(f.result() for f in fs)
    else: results.extend(map(safe,cases))
    for side in ['base','head']:
        group=[v for v in results if v['case'][:2]==(side,mode) and 'exit' in v]; times=[v['elapsed'] for v in group]; lat=[h[1] for v in group for h in v['hooks']]; median=statistics.median
        print('A summary',mode,side,len(group),'exit',collections.Counter(v['exit'] for v in group),'median ms',median(times) if times else None,'logs',sum(len(v['logs']) for v in group),'first hooks',len(lat),'ms min/median/max',(min(lat),median(lat),max(lat)) if lat else None,'hook results',collections.Counter((h[0],h[2]>0) for v in group for h in v['hooks']),'store ok',sum(v['check']=='ok' and not v['rollback_marker'] for v in group))
    if not any(v.get('exit')!=None and v['case'][1]==mode for v in results):break
assert not any('error' in v for v in results)
