import sys, pathlib
# Share only the fixture helpers, never execute the randomized driver on import.
exec(compile((pathlib.Path(__file__).with_name('probe.py')).read_text().split('\nrows=[]\n')[0], 'probe-helpers', 'exec'))

def hook(s, session, name):
    payload=json.dumps(dict(cwd=str(s.roots[0]),session_id=session,hook_event_name='SessionStart' if name=='session-start' else 'PostToolUse',source='startup',prompt='go'))
    start=time.monotonic()
    p=s.call(CLI+['hook','claude-code',name],input=payload)
    return dict(session=session,name=name,code=p.returncode,seconds=time.monotonic()-start,stdout=p.stdout,stderr=p.stderr)

def snap(s):
    p,v=s.status()
    return dict(code=p.returncode,holds=v.get('holds'),counts=v.get('testFileCounts'),knownFailures=v.get('knownFailures'),revision=v.get('revision'),daemon=v.get('daemon'))

def trace_window(s,label):
    if sys.platform!='linux': return dict(label=label,not_tested='Linux syscall tracer only')
    p=next((p for p in s.procs if p.poll() is None),None)
    if p is None:return dict(label=label,not_tested='no foreground owner')
    file=s.tmp/(label+'.strace')
    tr=subprocess.Popen(['sudo','-n','strace','-qq','-f','-tt','-e','trace=newfstatat,statx,lstat,openat','-p',str(p.pid),'-o',str(file)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
    time.sleep(3.2)
    if tr.poll() is None: tr.send_signal(signal.SIGINT)
    try:out,err=tr.communicate(timeout=5)
    except subprocess.TimeoutExpired:
        tr.terminate();out,err=tr.communicate(timeout=5)
    text=file.read_text() if file.exists() else ''
    rows=[line for line in text.splitlines() if '"' in line and ('/index"' in line or '"index"' in line)]
    return dict(label=label,seconds=3.2,index_syscalls=len(rows),rows=rows,stderr=err[-2000:])

def extra(case,seed):
    s=None
    row=dict(case=case,seed=seed)
    try:
        s=Series(seed)
        root=s.roots[0]
        if case=='submodule':
            superroot=s.tmp/'super';superroot.mkdir()
            old=s.roots[:];s.roots=[superroot]
            s.git('init','-q')
            s.git('-c','protocol.file.allow=always','submodule','add','-q',str(old[0]),'module')
            s.commit('submodule')
            s.roots=[superroot/'module'];root=s.roots[0]
            (root/'node_modules').mkdir()
            s.git('branch','side','origin/side')
        if case=='double-rebase':
            (root/'lib.mjs').write_text('export const x = 1; // ours second\n')
            s.commit('ours second')
            s.env['GIT_EDITOR']='true'
        if case=='lint':
            modules=pathlib.Path(os.environ['GITHUB_WORKSPACE'])/'node_modules'
            (root/'node_modules').rmdir()
            (root/'node_modules').symlink_to(modules,target_is_directory=True)
            config=json.loads((root/'squeal.config.json').read_text())
            config['lint']={'enabled':True,'tools':['oxlint']}
            (root/'squeal.config.json').write_text(json.dumps(config))
            (root/'lint.mjs').write_text('export const fine = 1;\n')
            s.commit('lint fixture')
        if case=='automatic-once':
            for name in ['x','y']:
                path=root/(name+'.test.mjs')
                path.write_text("import {appendFileSync} from 'node:fs';appendFileSync(new URL('./node_modules/audit.txt',import.meta.url), '%s\\n');\n"%name+path.read_text())
            s.commit('audit')
        s.start()
        p,v=s.status('--wait=20000','x.test.mjs','y.test.mjs')
        assert p.returncode==0,('baseline',p.stdout,p.stderr)
        row['baseline']=snap(s)
        if case=='poll-count':row['idle_trace']=trace_window(s,'idle')
        first=hook(s,'old','session-start') if case=='sessions' else None
        s.conflict('rebase' if case=='double-rebase' else 'merge')
        held=s.hold()
        row['held']=snap(s)
        if case=='poll-count':row['held_trace']=trace_window(s,'held')
        if case=='sessions':
            row['hooks']=[first,hook(s,'old','post-tool-batch'),hook(s,'old','post-tool-batch'),hook(s,'new','session-start'),hook(s,'new','post-tool-batch')]
            s.git('add','a')
            s.hold(count=1)
            row['hooks'].append(hook(s,'old','post-tool-batch'))
        if case=='unrelated':
            p,v=s.status('--wait=4000','y.test.mjs')
            row['unrelated_unchanged']=dict(code=p.returncode,selection=v.get('selection'),counts=v.get('testFileCounts'))
            with (root/'y.test.mjs').open('a') as f:f.write('// during hold\n')
            p,v=s.status('--wait=4000','y.test.mjs')
            row['unrelated_changed']=dict(code=p.returncode,selection=v.get('selection'),counts=v.get('testFileCounts'))
        if case=='double-rebase':
            (root/'lib.mjs').write_text('export const x = 1; // first resolved\n')
            s.git('add','lib.mjs','a')
            s.git('rebase','--continue',code=1)
            assert s.git('ls-files','-u')
            row['second_hold']=s.hold(count=1).get('holds')
            (root/'lib.mjs').write_text('export const x = 2; // second resolved\n')
            s.git('add','lib.mjs')
            s.git('rebase','--continue')
        elif case=='markers-staged':
            s.git('add','lib.mjs','a')
        elif case=='automatic-once':
            audit=root/'node_modules/audit.txt'
            row['audit_before']=audit.read_text().splitlines()
            with (root/'y.test.mjs').open('a') as f:f.write('// held\n')
            time.sleep(1.2)
            row['audit_held']=audit.read_text().splitlines()
            s.resolve('merge','add',expected=2)
            deadline=time.monotonic()+15
            while True:
                status=snap(s)
                if not status['holds'] and (status['counts'] or {}).get('current')==2:break
                if time.monotonic()>deadline:break
                time.sleep(.15)
            row['automatic_status']=status
            row['audit_after']=audit.read_text().splitlines()
        else:
            if case=='lint':
                (root/'lint.mjs').write_text('const neverUsed = 1;\n')
                p=s.run('lint','--json')
                row['lint_held']=dict(code=p.returncode,stdout=p.stdout,stderr=p.stderr)
            s.resolve('merge','add',expected=2)
        row['end']=s.settle()
        row['ok']=row['end']['ok']
        if case=='sessions':row['hooks'] += [hook(s,'old','post-tool-batch'),hook(s,'old','post-tool-batch'),hook(s,'new','post-tool-batch'),hook(s,'new','post-tool-batch')]
        if case=='poll-count':row['resolved_idle_trace']=trace_window(s,'resolved-idle')
        if case=='lint':
            p=s.run('lint','--json')
            row['lint_resolved']=dict(code=p.returncode,stdout=p.stdout,stderr=p.stderr)
    except Exception as e:
        row.update(ok=False,error=repr(e),traceback=traceback.format_exc())
    finally:
        if s:
            row['trace']=s.trace
            if not row.get('ok'):
                row['logs']=[]
                for log in s.logs:
                    log.flush();row['logs'].append(pathlib.Path(log.name).read_text()[-16000:])
            s.close()
        emit(**row)
    return row

cases=os.environ.get('REVIEW1138_CASES','double-rebase,submodule,automatic-once,markers-staged,unrelated,sessions,poll-count,lint').split(',')
rows=[extra(c,9000+i) for i,c in enumerate(cases)]
emit(summary=True,total=len(rows),exceptions=sum(not r.get('ok') for r in rows))
