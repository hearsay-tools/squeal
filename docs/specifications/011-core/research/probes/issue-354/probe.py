"""Throwaway minimal untracked node:test edit probe; no installed dependencies."""
import json, pathlib, shutil, subprocess, tempfile
root = pathlib.Path(__file__).resolve().parent
fixture = pathlib.Path(tempfile.mkdtemp(prefix='fixture-', dir=root))
cli = str(pathlib.Path.home() / '.codex/plugins/data/squeal-hearsay/bin/squeal')
logs = root / 'local-results.txt'
def run(args, cwd=fixture, limit=70):
    p = subprocess.run(args, cwd=cwd, text=True, capture_output=True, timeout=limit)
    value = f'$ {" ".join(args).replace(str(pathlib.Path.home()), "~")}\nexit {p.returncode}\n{p.stdout}{p.stderr}\n'
    with logs.open('a') as f: f.write(value.replace(str(pathlib.Path.home()), '~'))
    print(value.replace(str(pathlib.Path.home()), '~'), flush=True)
    return p
logs.write_text('')
run(['git','init','-q'])
(fixture / 'package.json').write_text(json.dumps({'name':'issue-354-probe','private':True})+'\n')
(fixture / 'squeal.config.json').write_text(json.dumps({'baseline':{'onStart':'lookup-only'},'nodeTest':[{'name':'root:test:unit','argv':[],'include':['.github/scripts/*.test.cjs']}]})+'\n')
run(['git','add','package.json','squeal.config.json'])
run(['git','-c','user.name=Research probe','-c','user.email=probe@example.invalid','commit','-qm','fixture baseline'])
run([cli,'--version'])
run([cli,'checks'])
try:
    run([cli,'start'])
    test = fixture / '.github/scripts/resolve-codex-thread.test.cjs'
    test.parent.mkdir(parents=True,exist_ok=True)
    for i in range(1,5):
        test.write_text(f"const test = require('node:test');\nconst assert = require('node:assert/strict');\ntest('edit {i}', () => assert.equal({i}, {i}));\n")
        run(['git','status','--porcelain'])
        run([cli,'status','--wait','60000',str(test.relative_to(fixture))])
    run([cli,'run','tests',str(test.relative_to(fixture)),'--wait','60000'])
finally:
    run([cli,'stop'])
    shutil.rmtree(fixture)
