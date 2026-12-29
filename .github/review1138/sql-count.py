import sys, pathlib
exec(compile((pathlib.Path(__file__).with_name('probe.py')).read_text().split('\nrows=[]\n')[0], 'probe-helpers', 'exec'))
s=Series(15000)
try:
    root=s.roots[0]
    config=json.loads((root/'squeal.config.json').read_text());config['complexity']={'enabled':False}
    (root/'squeal.config.json').write_text(json.dumps(config));s.commit('no code scan')
    folder=s.tmp/'sql';folder.mkdir()
    s.env['SQUEAL_REVIEW_SQL_DIR']=str(folder)
    s.start();s.status('--wait=15000','x.test.mjs','y.test.mjs')
    def counts():
        return {p.name:len([v for v in p.read_bytes().split(b'\x00') if v]) for p in folder.glob('*.sql')}
    def call(name,event):
        before=counts()
        payload=json.dumps(dict(cwd=str(root),session_id='sql',hook_event_name=event,source='startup',prompt='go',tool_name='Read',tool_input={'file_path':str(root/'x.test.mjs')},tool_calls=[{'tool_name':'Read','tool_input':{'file_path':str(root/'x.test.mjs')},'tool_use_id':'read','tool_output':'','tool_output_error':False}]))
        p=subprocess.Popen(CLI+['hook','claude-code',name],cwd=root,env=s.env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        out,err=p.communicate(payload,timeout=20)
        after=counts();own=folder/(str(p.pid)+'.sql')
        sql=[v.decode(errors='replace') for v in own.read_bytes().split(b'\x00') if v] if own.exists() else []
        daemon=sum(after[k]-before.get(k,0) for k in before if k in after)
        emit(hook=name,phase=phase,code=p.returncode,hook_sql=len(sql),daemon_sql=daemon,merge_reads=sum('meta' in q and 'SELECT' in q.upper() for q in sql),statements=sql,stdout=out,stderr=err)
    phase='idle'
    for name,event in [('session-start','SessionStart'),('user-prompt-submit','UserPromptSubmit'),('pre-tool-use','PreToolUse'),('post-tool-batch','PostToolUse'),('stop','Stop')]:call(name,event)
    s.conflict('merge');s.hold();phase='held'
    for name,event in [('user-prompt-submit','UserPromptSubmit'),('pre-tool-use','PreToolUse'),('post-tool-batch','PostToolUse')]:call(name,event)
finally:s.close()
