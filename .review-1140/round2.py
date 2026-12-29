import json, os, pathlib, time
from probe import Repo, VERSION, clean, emit, random_series

def measured(r, label, paths, root=None, **extra):
    before=r.counts()
    t=time.monotonic()
    out=r.call('status','--wait=8000',*paths,'--json',root=root)
    elapsed=time.monotonic()-t
    after=r.counts()
    human=r.call('status','--wait=1000',*paths,root=root)
    emit('round2',label=label,before=before,after=after,afterHuman=r.counts(),elapsed=elapsed,code=out['code'],json=clean(out['json']),text=human['text'].replace(str(r.home),'<fixture>'),humanCode=human['code'],stderr=out['stderr'],**extra)

def repeat_commit():
    rows=[(65,'none',False,True,True),(68,'pass',False,False,False),(71,'pass',True,True,False),(74,'fail',True,False,False)]
    times=40 if VERSION in ['stable','base','head'] else 3
    for index,earlier,active,multi,overlap in rows:
        for repeat in range(times):
            r=None
            try:
                r=Repo('commit',earlier,active,overlap=overlap)
                result=r.commit('moment')
                assert result.returncode==0, result.stderr
                measured(r,'row'+str(index),['left.test.mjs','fast.test.mjs'] if multi else ['left.test.mjs'],repeat=repeat)
            except Exception as e: emit('round2-error',label='row'+str(index),repeat=repeat,error=repr(e))
            finally:
                if r: r.close()

def variants():
    cases=['amend','two-commits','sibling-commit','unrelated','empty-commit','manual','closed-commit','closed-pause','closed-stop','git-reader-failed','no-match','restart','pause-due','stop-due']
    for case in cases:
        r=None; other=None
        try:
            tier={'manual':'manual','closed-pause':'pause','closed-stop':'stop','pause-due':'pause','stop-due':'stop'}.get(case,'commit')
            r=Repo(tier,'none',True)
            root=r.root
            paths=['left.test.mjs','fast.test.mjs']
            if case=='amend':
                r.git('add','.')
                result=r.git('-c','user.name=Review','-c','user.email=review@example.org','commit','--amend','-qm','amend')
                assert result.returncode==0, result.stderr
            elif case=='two-commits':
                assert r.commit('first').returncode==0
                r.write('left',False,4)
                assert r.commit('second').returncode==0
            elif case=='sibling-commit':
                other=r.home/'sibling'
                result=r.git('worktree','add','-qb','sibling',str(other))
                assert result.returncode==0, result.stderr
                (other/'node_modules').mkdir(exist_ok=True)
                r.call('start',root=other)
                r.hook('session-start','SessionStart',root=other)
                r.hook('user-prompt-submit','UserPromptSubmit',root=other)
                r.call('status','--wait=15000','fast.test.mjs','--json',root=other)
                r.write('left',False,5,root=other)
                assert r.commit('sibling',root=other).returncode==0
                root=other
            elif case=='unrelated':
                (r.root/'unrelated.txt').write_text('no imports\n')
                r.git('add','unrelated.txt')
                result=r.git('-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','unrelated')
                assert result.returncode==0, result.stderr
            elif case=='empty-commit':
                result=r.git('-c','user.name=Review','-c','user.email=review@example.org','commit','--allow-empty','-qm','empty')
                assert result.returncode==0, result.stderr
            elif case=='git-reader-failed':
                r.call('stop','--until-start')
                shim=r.home/'bin'; shim.mkdir()
                git=shim/'git'
                git.write_text('#!/bin/sh\ncase " $* " in *" ls-tree "*) exit 1 ;; esac\nexec /usr/bin/git "$@"\n')
                git.chmod(0o755)
                r.env['PATH']=str(shim)+':'+r.env['PATH']
                r.call('start')
                r.hook('session-start','SessionStart')
                r.hook('user-prompt-submit','UserPromptSubmit')
                r.call('status','--wait=15000','fast.test.mjs','--json')
                assert r.commit('failed-reader').returncode==0
            elif case=='no-match': paths=['absent.test.mjs']
            elif case=='restart':
                r.call('status','left.test.mjs','--json')
                r.call('stop','--until-start')
                r.call('start')
                r.hook('session-start','SessionStart')
                r.hook('user-prompt-submit','UserPromptSubmit')
            elif case in ['pause-due','stop-due']: r.hook('stop','Stop')
            measured(r,case,paths,root=root)
        except Exception as e: emit('round2-error',label=case,error=repr(e))
        finally:
            if other: r.call('stop','--until-start',root=other)
            if r: r.close()

repeat_commit()
variants()
random_series()
