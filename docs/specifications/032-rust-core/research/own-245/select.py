"""032-1102: compare the selection plan with an independent Vitest run."""
from pathlib import Path
import json, time, secrets, subprocess as sp, sys, tempfile

root = Path.cwd()
vitest = ['node', str(root/'node_modules/vitest/vitest.mjs'), 'run']

def check(side, case):
    cli = (['node', str(root/'stable/plugins/claude-code/dist/cli/squeal.mjs')]
           if side == 'stable' else [str(root/'new/bin/squeal')])
    with tempfile.TemporaryDirectory(dir=root) as folder:
        d = Path(folder); work = d/'repo'; work.mkdir(); (work/'test').mkdir()
        def run(*cmd, rc=0):
            p = sp.run(cmd, cwd=work, capture_output=True, timeout=100)
            if p.returncode != rc: raise ValueError(cmd[0].split('/')[-1], p.returncode)
            return p.stdout
        def commit():
            run('git','add','.')
            run('git','-c','user.name=t','-c','user.email=t@example.com','commit','-qm','fixture',
                '-m','Co-Authored-By: Codex <noreply@openai.com>')
        def change():
            target.write_text('VITE_SQUEAL_1102=' + secrets.token_hex(4) + '\n')
        def plan(*opts):
            run(*cli,'ci','select','--export',str(d/'base.gz'),'--out',str(d/'plan'),*opts)
            p = json.loads((d/'plan').read_text()); projects=p['projects']
            reasons = [r.split(':')[0] for r in p['reasons'] if r.split(':')[0] in ['no-commit','error','no-export','missing-test-patterns','environment-mismatch','global-trigger','new-project','runner-file']]
            return dict(full=p['full'],reasons=reasons,selected=sum(len(x['selected']) for x in projects),
                        kept=sum(len(x['kept']) for x in projects))
        run('git','init','-q')
        (work/'package.json').write_text('{"private":true,"type":"module","name":"env-fixture"}')
        (work/'.gitignore').write_text('.env.local\nnode_modules\n')
        (work/'vitest.config.ts').write_text('export default { test: { include: ["test/**/*.test.ts"] } }')
        for name in 'abcd':
            (work/f'test/{name}.test.ts').write_text('''import { expect, it } from "vitest";
it("flag absent", () => expect(import.meta.env.VITE_SQUEAL_1102).toBeUndefined());\n''')
        target = work/('.env.local' if 'ignored' in case else '.env.test')
        if 'change' in case: target.write_text('# absent\n')
        commit()
        time.sleep(2.5)  # let the fixture settle before record certifies reads
        run(*cli,'ci','record','--out',str(d/'parts'),'--',*vitest)
        if case=='ignored-change-before-export': change()
        export = sp.run([*cli,'ci','export','--parts',str(d/'parts'),'--with-input-hashes','--out',str(d/'base.gz')],
                        cwd=work,capture_output=True,timeout=100)
        if export.returncode:
            refused = b'another environment' in export.stderr or b'refused' in export.stderr
            print(json.dumps(dict(side=side,case=case,export=export.returncode,refused=refused)),flush=True)
            assert refused and case=='ignored-change-before-export'
            return
        control=plan()
        if case!='ignored-change-before-export': change()
        (work/'note.md').write_text('next revision\n'); commit()
        default=plan(); strict=plan('--match-runner-env')
        run(*vitest,'--reporter=json','--outputFile='+str(d/'plain'),rc=1)
        failures=json.loads((d/'plain').read_text())['numFailedTests']
        print(json.dumps(dict(side=side,case=case,control=control,default=default,strict=strict,failures=failures)),flush=True)
        assert failures==4 and not control['full'] and control['kept']==4

ok=True
for side in ('stable','new'):
    for case in ('tracked-add','ignored-add','ignored-change-before-export','tracked-change'):
        try: check(side,case)
        except Exception as e:
            import traceback
            print(side,case,type(e).__name__,[f.lineno for f in traceback.extract_tb(e.__traceback__)])
            ok=False
sys.exit(not ok)
