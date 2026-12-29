"""One home, repo and daemon per cell. No named wait on the observed test."""
import concurrent.futures, shutil, json, os, pathlib, sqlite3, subprocess, sys, tempfile, time, traceback

root = pathlib.Path.cwd()
archive = root / 'stable'
node = ['node', '--disable-warning=ExperimentalWarning']
claude = archive / 'plugins/claude-code/dist'
codex = archive / 'plugins/codex'
tier = sys.argv[1]

def now():
    return time.time_ns() // 1_000_000

def one(version, case, i, home, row):
    repo = home / 'repo'
    repo.mkdir()
    (repo / 'node_modules').mkdir()
    source = repo / 'left.mjs'
    test = repo / 'left.test.mjs'
    marks = home / 'starts'
    adapter = 'codex' if case == 'codex' else 'claude-code'
    old = case == 'review-control'
    env = dict(PATH=os.environ['PATH'], HOME=str(home), PWD=str(repo), TMPDIR=str(home),
               XDG_RUNTIME_DIR=str(home), GIT_NO_REPLACE_OBJECTS='1')
    if adapter == 'codex':
        data = home / 'data'
        env.update(CODEX_HOME=str(home/'.codex'), PLUGIN_ROOT=str(codex), PLUGIN_DATA=str(data), SQUEAL_HOOK_DEBUG='1')
        if version == 'stable':
            shutil.copytree(archive/'plugins/codex-runtime',data/'versions/0.1.812')
            (data/'runtime').mkdir()
            (data/'runtime/current.json').write_text(json.dumps({'schema':1,'version':'0.1.812'}))
    cli = node + [claude/'cli/squeal.mjs'] if version == 'stable' else [root/'rust/target/debug/squeal']
    def run(cmd, payload=None):
        return subprocess.run(cmd, cwd=repo, env=env, input=payload, capture_output=True,
                              text=True, timeout=25)
    def git(*args):
        run(['git','-c','user.name=Fixture','-c','user.email=t@example.org',*args]).check_returncode()
    def output(p):
        return dict(code=p.returncode, out=p.stdout.replace(str(home),'<sandbox>'), err=p.stderr[:500].replace(str(home),'<sandbox>'))
    def hook(entry, **fields):
        name = 'stop' if entry == 'stop-slow' else entry
        samples = 'test/fixtures/codex-hooks/app-server' if adapter == 'codex' else 'test/harness/recorded'
        data = json.loads((archive / samples / (name+'.json')).read_text())
        if old:
            data = dict(hook_event_name=data['hook_event_name'], source='startup', prompt='continue')
        if name == 'stop':
            data['stop_hook_active'] = False
        data.update(cwd=str(repo), session_id='review', **fields)
        if not old:
            data['transcript_path'] = str(home/'rollout-review.jsonl')
        if version == 'native' or old:
            cmd = cli + ['hook',adapter,entry]
        else:
            if adapter == 'codex':
                hooks=json.loads((codex/'hooks/hooks.json').read_text())['hooks']
                commands=hooks[data['hook_event_name']][0]['hooks']
                cmd=['bash','-c',commands[int(entry=='stop-slow')]['command']]
            else:
                cmd = node + [claude/(entry+'.mjs')]
        began = now()
        p = run(cmd, json.dumps(data))
        return dict(begin=began, end=now(), **output(p))
    def turns():
        with sqlite3.connect(f'file:{repo}/.git/squeal/store.sqlite?mode=ro', uri=True) as db:
            return [json.loads(v) for v, in db.execute("SELECT value FROM meta WHERE key LIKE 'turn:%'")]
    def status():
        p = run(cli+['status','--json'])
        v = json.loads(p.stdout)
        groups = [g for g in (v.get('groupTiers') or []) if g['name']=='suite']
        return dict(at=now(), code=p.returncode, revision=v.get('revision'), groups=groups,
                    listed=v.get('testFilesListed'), failures=len(v.get('knownFailures') or []),
                    outstanding=v.get('outstanding'), turns=turns())
    def starts():
        return [json.loads(line) for line in marks.read_text().splitlines()] if marks.exists() else []
    git('init','-q')
    config = {'coverage':{'enabled':False}, 'baseline':{'onStart':'lookup-only'},
              'nodeTest':[{'name':'app','include':['*.test.mjs']}],
              'checks':[{'name':'suite','runner':'nodeTest','at':tier,'tests':['left.test.mjs']}]}
    (repo/'squeal.config.json').write_text(json.dumps(config))
    (repo/'.gitignore').write_text('node_modules/\n')
    (repo/'fast.test.mjs').write_text("import test from 'node:test';test('fast',()=>{});\n")
    code = "import test from 'node:test';import {appendFileSync} from 'node:fs';import {x} from './left.mjs';\n"
    code += f"appendFileSync({json.dumps(str(marks))},JSON.stringify([Date.now(),x,0])+'\\n');\n"
    code += "test('held',async()=>{await new Promise(r=>setTimeout(r,140))});\n"
    test.write_text(code)
    source.write_text('export const x=0;\n')
    git('add','.')
    git('commit','-qm','initial')
    try:
        row['started'] = output(run(cli+['start']))
        row['session'] = hook('session-start')
        if case != 'closed':
            row['prompt'] = hook('user-prompt-submit', prompt='continue')
        ready = run(cli+['status','--wait=15000','fast.test.mjs','--json'])
        row['fast'] = ready.returncode
        row['initial'] = status()
        command = "printf 'export const x=1;\\n' >left.mjs"
        if case in ['edit','bash','codex']:
            if case == 'codex':
                tool = 'apply_patch'
                fields = dict(patch='*** Begin Patch\n*** Update File: left.mjs\n@@\n-export const x=0;\n+export const x=1;\n*** End Patch')
            elif case == 'edit':
                tool = 'Edit'
                fields = dict(file_path=str(source), old_string='x=0', new_string='x=1', replace_all=False)
            else:
                tool = 'Bash'
                fields = dict(command=command)
            call = dict(tool_name=tool, tool_input=fields, tool_use_id='edit1')
            row['pre'] = hook('pre-tool-use', **call)
        row['edit'] = now()
        if case == 'bash':
            run(['bash','-c',command]).check_returncode()
        elif case in ['outside','closed','review-control']:
            test.write_text(code.replace('x,0]', 'x,1]'))
        else:
            source.write_text('export const x=1;\n')
        if case == 'codex':
            row['post'] = hook('post-tool-use', **call, tool_response='Success. Updated left.mjs')
        elif case in ['edit','bash']:
            row['post'] = hook('post-tool-batch', tool_calls=[dict(**call,tool_output='OK',tool_output_error=None)])
        if old:
            row['sync'] = run(cli+['status','left.test.mjs','--json']).returncode
        else:
            time.sleep(1)
        row['before'] = status()
        assert any(v.get('turn')=='in-turn' for t in row['before']['turns'] for v in t.values() if isinstance(v,dict)), row['before']
        if case != 'closed':
            row['stopAt'] = now()
            if old:
                row['stop'] = [hook('stop')]
            else:
                with concurrent.futures.ThreadPoolExecutor(2) as pool:
                    row['stop'] = list(pool.map(hook,['stop','stop-slow']))
            row['returned'] = now()
        row['immediate'] = status()
        end = time.monotonic()+5
        while time.monotonic()<end and not any(x or y for _,x,y in starts()):
            time.sleep(.04)
        time.sleep(.6)
        row['after'] = status()
        row['next'] = hook('user-prompt-submit',prompt='next')
        row['final'] = status()
        row['starts'] = starts()
        row['snapshot'] = json.loads(run(cli+['status','left.test.mjs','--json']).stdout).get('selection')
    finally:
        row['shutdown'] = output(run(cli+['stop','--until-start']))

with open(tier+'.jsonl','w') as rows:
    errors = 0
    for i in range(10):
        for case in ['codex']:
            for ver in (['stable','native'] if i%2==0 else ['native','stable']):
                row = dict(version=ver, case=case, tier=tier, repeat=i)
                try:
                    with tempfile.TemporaryDirectory(prefix='sq1155-',dir='/tmp') as tmp:
                        one(ver, case, i, pathlib.Path(tmp), row)
                except Exception:
                    row['error']=traceback.format_exc()
                    errors += 1
                    print(row['error'],flush=True)
                print(json.dumps(row), file=rows, flush=True)
                print(i, case, ver, row.get('fast'), row.get('starts'),flush=True)
    assert errors==0, errors
