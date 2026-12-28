"""Settings follow-up requested by the coordinator; GitHub only."""
import importlib.util, json, os, pathlib, subprocess, sys, time
assert os.environ.get('GITHUB_ACTIONS') == 'true'
spec = importlib.util.spec_from_file_location('probe', pathlib.Path(__file__).with_name('review-1097-cases.py'))
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)

class Fixture(p.Fixture):
    def call(self, *args, **kwargs):
        if args == ('start',) and not getattr(self, 'bootstrapped', False):
            self.bootstrapped = True
            self.test.write_text(self.test.read_text() + "\ntest('settings',()=>{fs.appendFileSync(os.homedir()+'/values',(process.env.REVIEW_SETTING||'old')+'\\n');});\n")
            for git_args in (['add','x.test.mjs'], ['-c','user.name=Review','-c','user.email=review@example.invalid','commit','-qm','settings marker']):
                subprocess.run(['git',*git_args],cwd=self.root,env=self.env,check=True,capture_output=True)
            ssh = self.home/'ssh'
            ssh.write_text(ssh.read_text().replace("record('ssh.jsonl', command)", "record('ssh.jsonl', {'target':sys.argv[-2], 'command':command})"))
        return super().call(*args, **kwargs)

case = sys.argv[1]
for round_no in range(1,4):
    row={'case':'B-policy', 'name':case, 'round':round_no, 'values':{}}
    for build in ('base','head'):
        f=Fixture(build, 'B-policy-'+case+'-'+str(round_no))
        try:
            first=p.retained(f, True)
            if case=='environment':
                f.config['nodeTest'][0]['env']={'REVIEW_SETTING':'new'}
                f.write_config()
                time.sleep(.8)
                f.open()
                current_ms,snap=f.wait_current(15)
                time.sleep(2)
            elif case=='pool-switch':
                settings=json.loads(f.pool_file.read_text())
                replacement=dict(settings['pools']['box'],target='fake-next')
                settings['pools']={'next':replacement}
                settings['repositories'][str(f.root)]['stack']=['next']
                f.pool_file.write_text(json.dumps(settings))
                stop=f.spawn('stop')
                time.sleep(.5)
                f.open()
                stopped=f.finish(stop,20)
                start=f.call('start',timeout=20)
                time.sleep(2)
                old_runs=f.count()
                old_executions=f.executions()
                dormant=f.snapshot()
                explicit=f.call('run','--all','--force','--wait','20000')
                current_ms,snap=f.wait_current(15)
            else:
                assert case=='remote-off'
                f.config['remote']={'allowed':False}
                f.write_config()
                time.sleep(.8)
                f.open()
                current_ms,snap=f.wait_current(6)
            values=f.home/'there/values'
            targets=[]
            log=f.home/'ssh.jsonl'
            if log.exists():
                targets=[json.loads(line)['value']['target'] for line in log.read_text().splitlines()]
            result={'client':first,'runs':f.count(),'executions':f.executions(),'values':values.read_text().splitlines() if values.exists() else [],
                    'targets':targets,'allCurrentMs':current_ms,'snapshot':snap}
            if case=='pool-switch':
                result.update({'beforeExplicitRuns':old_runs,'beforeExplicitExecutions':old_executions,'dormant':dormant,
                               'stop':stopped,'start':start,'explicit':explicit})
            row['values'][build]=result
        except Exception as e:
            row['values'][build]={'unfinished':True,'error':repr(e)}
        finally:
            f.close()
    p.emit(row)
