import sys, pathlib
exec(compile((pathlib.Path(__file__).with_name('probe.py')).read_text().split('\nrows=[]\n')[0], 'probe-helpers', 'exec'))

def boundary(s,session,name):
    payload=json.dumps(dict(cwd=str(s.roots[0]),session_id=session,hook_event_name='SessionStart' if name=='session-start' else 'PostToolUse',source='startup',prompt='go'))
    before=s.git('ls-files','-u')
    began=time.monotonic()
    p=s.call(CLI+['hook','claude-code',name],input=payload)
    return dict(code=p.returncode,seconds=time.monotonic()-began,unmerged_before=before,unmerged_after=s.git('ls-files','-u'),stdout=p.stdout,stderr=p.stderr)

def race(seed,method,style,files):
    s=None;row=dict(seed=seed,method=method,style=style,files=files)
    try:
        s=Series(seed)
        root=s.roots[0]
        config=json.loads((root/'squeal.config.json').read_text());config['complexity']={'enabled':False}
        (root/'squeal.config.json').write_text(json.dumps(config))
        s.commit('disable code scan')
        if style=='gated-git':
            folder=s.tmp/'bin';folder.mkdir()
            realgit=shutil.which('git')
            wrapper=folder/'git'
            wrapper.write_text('#!/bin/sh\nif [ -f '+str(s.tmp/'gate')+' ] && [ "$PPID" = "$(cat '+str(s.tmp/'owner')+')" ]; then\n touch '+str(s.tmp/'entered')+'\n sleep 4\nfi\nexec '+realgit+' "$@"\n')
            wrapper.chmod(0o755)
            s.env['PATH']=str(folder)+':'+s.env['PATH']
        if files:
            folder=root/'many';folder.mkdir()
            for i in range(files):
                d=folder/str(i//100);d.mkdir(exist_ok=True)
                (d/('%d.mjs'%i)).write_text('export const v = %d;\n'%i)
            s.commit('many files')
        s.start()
        p,v=s.status('--wait=30000','x.test.mjs','y.test.mjs')
        assert p.returncode==0,('baseline',p.returncode)
        row['initial_hook']=boundary(s,'old','session-start')
        s.conflict('merge')
        row['held']=s.hold().get('holds')
        if style=='gated-git':
            owner=next(p.pid for p in s.procs if p.poll() is None)
            (s.tmp/'owner').write_text(str(owner))
            (s.tmp/'gate').write_text('delay the real git pass\n')
        if method=='abort':s.git('merge','--abort')
        else:s.resolve('merge','add',expected=2)
        if style=='gated-git':
            # A real tracked edit requests a comparison. The daemon still calls
            # real Git, with a controlled slow read like a large index pass.
            with (root/'y.test.mjs').open('a') as f:f.write('// long pass\n')
            by=time.monotonic()+3
            while not (s.tmp/'entered').exists() and time.monotonic()<by:time.sleep(.01)
            row['git_pass_entered']=(s.tmp/'entered').exists()
        row['hook']=boundary(s,'old','post-tool-batch')
        row['later_start']=boundary(s,'new','session-start')
        if style=='gated-git':(s.tmp/'gate').unlink()
        row['end']=s.settle()
        row['ok']=row['end']['ok']
    except Exception as e:row.update(ok=False,error=repr(e),traceback=traceback.format_exc())
    finally:
        if s:
            row['trace']=[t for t in s.trace if t[:1]!=['cli'] or t[2]!=['status','--json']]
            s.close()
        emit(**row)

for i,(method,style,files) in enumerate([
    ('add','immediate',0),('abort','immediate',0),
    ('add','long-pass',30000),('abort','long-pass',30000),
    ('add','gated-git',0),('abort','gated-git',0),
]):race(12000+i,method,style,files)
