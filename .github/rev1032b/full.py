"""Comparative checks use observed status, actual database keys and real plain exits."""
from probe import *
import re,shlex,concurrent.futures as futures

def clean(text):return re.sub(r'\x1b\[[0-9;]*m','',text)
def context(h):
    data=parsed(h)
    return data.get('hookSpecificOutput',{}).get('additionalContext','') or data.get('reason','')
def notice_count(hooks,good):
    texts=[context(h) for h in hooks]
    if good:
        return sum(sum(map(int,re.findall(r'PASS\s+(\d+) checks recovered',t)))+len(re.findall(r'^PASS\s+[^\n].*FAIL -> PASS',re.sub(r'^PASS\s+\d+ checks recovered[^\n]*','',t,flags=re.M),re.M)) for t in texts)
    return sum(len(re.findall(r'^FAIL\s+',t,re.M)) for t in texts)

class Mixed(Fixture):
    def __init__(self,lab,tag,name='mixed',remote=True,count=3):
        super().__init__(lab,tag,runner=name,count=count,remote=remote)
        self.each=count;self.count=4*count;self.gate='/tmp/r1032b-gate-'+str(uuid.uuid4())
        self.put('.gitignore',(self.root/'.gitignore').read_text()+'.hold\n')
        self.put('source.cjs','exports.value=1;\n');self.put('source_py.py','value=1\n')
        self.put('jest.config.cjs',"module.exports={testEnvironment:'node',testMatch:['**/j/*.test.cjs'],maxWorkers:1};\n")
        self.put('pyproject.toml','[tool.pytest.ini_options]\npythonpath=["."]\ntestpaths=["py"]\n')
        for n in range(count):
            self.put(f'nt/n{n}.test.mjs',f"import test from 'node:test';import assert from 'node:assert/strict';import {{value}} from '../source.mjs';test('value{n}',()=>assert.equal(value,1));\n")
            self.put(f'j/j{n}.test.cjs',f"const {{value}}=require('../source.cjs');test('value{n}',()=>expect(value).toBe(1));\n")
            self.put(f'py/test_p{n}.py',f"from source_py import value\ndef test_value{n}():\n assert value==1\n")
        config=json.loads((self.root/'squeal.config.json').read_text());config.update(nodeTest=[{'name':'nt','include':['nt/*.test.mjs']}],jest=[{'name':'jest','cwd':'.','config':'jest.config.cjs','include':['j/*.test.cjs']}],pytest=[{'name':'py','cwd':'.','python':'/opt/review1032b-venv','include':['py/test_*.py']}]);self.put('squeal.config.json',json.dumps(config));self.git('add','-A');self.git('commit','-qm','four actual runners')
    def edit(self,good,step):
        self.edited_at=time.time_ns()//1000;value=int(good)
        hold="import fs from 'node:fs';import {setTimeout as sleep} from 'node:timers/promises';for(let i=0;fs.existsSync("+json.dumps(self.gate)+")&&i<200;i++)await sleep(100);\n"
        self.put('source.mjs',hold+f'export const value={value}; // edit{step}\n')
        self.put('source.cjs',"const fs=require('node:fs');for(let i=0;fs.existsSync("+json.dumps(self.gate)+")&&i<200;i++)Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,100);\n"+f'exports.value={value}; // edit{step}\n')
        self.put('source_py.py',"import os,time\nfor _i in range(200):\n if not os.path.exists("+repr(self.gate)+"): break\n time.sleep(.1)\n"+f'value={value} # edit{step}\n')
    def hashes(self,path):
        return {n:hashlib.sha256((self.root/n).read_bytes()).hexdigest() for n in [path,'source.mjs','source.cjs','source_py.py','vitest.config.mjs','jest.config.cjs','pyproject.toml','package.json','package-lock.json']}
    def compare(self,phase,status,files,hooks):
        db=self.db_rows();assert len(db)==self.count,(len(db),db)
        root=self.remote_root() if self.remote else str(self.root)
        for path,file in sorted(files.items()):
            local=self.hashes(path)
            code="import hashlib,json,pathlib;root=pathlib.Path('.');print(json.dumps({p:hashlib.sha256((root/p).read_bytes()).hexdigest() for p in "+repr(list(local))+"}))"
            hashes=self.lab.ssh('cd '+shlex.quote(root)+' && python3 -c '+shlex.quote(code)) if self.remote else run(['python3','-c',code],root,self.env)
            assert hashes['code']==0 and parsed(hashes)==local,(local,hashes)
            if path.startswith('v/'):
                runner='vitest';args=['node','node_modules/vitest/vitest.mjs','run','--config','vitest.config.mjs',path];executed=lambda r:re_has_test(r)
            elif path.startswith('nt/'):
                runner='node-test';args=['node','--test','--test-reporter=tap',path];executed=lambda r:bool(re.search(r'# tests 1\b',clean(r['out']+r['err'])))
            elif path.startswith('j/'):
                runner='jest';args=['node','node_modules/jest/bin/jest.js','--config','jest.config.cjs','--runInBand','--runTestsByPath',path];executed=lambda r:bool(re.search(r'Test Suites:\s+1 (passed|failed)',clean(r['out']+r['err'])))
            else:
                runner='pytest';args=['/opt/review1032b-venv/bin/python','-m','pytest','-q',path];executed=lambda r:bool(re.search(r'1 (passed|failed)',r['out']+r['err']))
            plain=self.lab.ssh('cd '+shlex.quote(root)+' && '+shlex.join(args),timeout=60) if self.remote else run(args,root,self.env,timeout=60)
            assert plain['code'] in [0,1] and executed(plain),(path,plain)
            wanted='pass' if plain['code']==0 else 'fail';row=db[path];match=file['verdict']==row['outcome']==row['result_outcome']==wanted and file['state']=='current' and row['validity']=='current' and bool(row['key'])
            emit(type='comparison',tag=self.tag,fixture=self.runner,runner=runner,phase=phase,path=path,remote=self.remote,remote_root=root,edit_at_us=self.edited_at,message_at_us=[h['end_us'] for h in hooks if h['out']],stored_verdict=row['outcome'],stored_key=row['key'],stored_revision=row['revision'],stored_result=row,status_file=file,plain_exit=plain['code'],plain=plain,byte_hashes=local,remote_hashes=parsed(hashes),match=match)
            assert match,(file,row,plain)
    def drain(self,hooks,good):
        began=time.monotonic()
        for _ in range(30):
            if notice_count(hooks,good)>=self.count:break
            hooks.append(self.hook());time.sleep(.3)
        hooks.extend([self.hook(),self.hook('stop'),self.hook()])
        n=notice_count(hooks,good);emit(type='delivery',tag=self.tag,fixture=self.runner,good=good,expected=self.count,actual=n,elapsed_s=time.monotonic()-began,hooks=hooks)
        assert n==self.count,(good,n,self.count)
    def finish(self):
        self.lab.ssh('rm -f '+shlex.quote(self.gate));self.save();self.hook('session-end');self.cli('stop','--until-start',timeout=60)

def sequence(lab,tag,remote=True):
    f=Mixed(lab,tag,'mixed' if remote else 'local',remote)
    try:
        began=time.monotonic();start=f.cli('start');assert start['code']==0,start
        hooks=[f.hook('session-start')];status,files=f.settle('pass',240);hooks.append(f.hook());elapsed=time.monotonic()-began
        f.compare('baseline',status,files,hooks);emit(type='timing',tag=tag,remote=remote,phase='first',elapsed_s=elapsed)
        began=time.monotonic();forced=f.cli('run','--all','--force','--wait','120000',timeout=150);status,files=f.settle('pass',240);elapsed=time.monotonic()-began
        assert forced['code']==0,forced
        f.compare('run-all',status,files,[]);emit(type='timing',tag=tag,remote=remote,phase='run-all',elapsed_s=elapsed)
        for step in range(4):
            good=bool(step%2);began=time.monotonic();f.edit(good,step);hooks=[f.hook()];status,files=f.settle('pass' if good else 'fail',240);f.drain(hooks,good);elapsed=time.monotonic()-began
            f.compare(f'edit{step}',status,files,hooks);emit(type='timing',tag=tag,remote=remote,phase='fix' if good else 'break',step=step,elapsed_s=elapsed)
        emit(type='executed',tag=tag,remote=remote,cells=6,file_comparisons=6*f.count,expected=72)
    finally:f.finish()

def arm(f,stage,action,runner='vitest'):
    for n in ['hit.json','release']:(f.wire/n).unlink(missing_ok=True)
    (f.wire/'arm.json').write_text(json.dumps(dict(stage=stage,action=action,runner=runner,armed_at_us=time.time_ns()//1000)))
def await_hit(f,limit=60):
    end=time.monotonic()+limit
    while time.monotonic()<end:
        if (f.wire/'hit.json').exists():return json.loads((f.wire/'hit.json').read_text())
        time.sleep(.05)
    raise RuntimeError('fault stage not reached '+str(f.wire))

def cuts(lab,tag):
    f=Mixed(lab,tag,'cuts',True,count=2)
    try:
        assert f.cli('start')['code']==0;f.hook('session-start');status,files=f.settle('pass',240);f.hook();f.compare('baseline',status,files,[])
        for step,stage in enumerate(['listing','run','save']):
            root=f.remote_root()
            if stage=='run':assert lab.ssh('touch '+shlex.quote(f.gate))['code']==0
            arm(f,stage,'cut');f.edit(False,'cut'+str(step));hooks=[f.hook()];hit=await_hit(f)
            time.sleep(2);during=f.snapshot();hooks.append(f.hook('stop'))
            assert lab.ssh('rm -f '+shlex.quote(f.gate))['code']==0
            retry=f.cli('retry','v/t0.test.mjs','--reason','environment');hooks.append(f.hook());status,files=f.settle('fail',240)
            f.drain(hooks,False);f.compare(stage+'-restored-fail',status,files,hooks)
            emit(type='cut',tag=tag,stage=stage,hit=hit,during=during,retry=retry,restored_at_us=time.time_ns()//1000)
            f.edit(True,'repair'+str(step));hooks=[f.hook()];status,files=f.settle('pass',240);f.drain(hooks,True);f.compare(stage+'-repaired',status,files,hooks)
        emit(type='executed-cuts',tag=tag,cells=7,file_comparisons=56,expected=56)
    finally:f.finish()

if __name__=='__main__':
    lab=Lab()
    try:
        mode=sys.argv[1]
        errors=[]
        tags=['stable'] if mode=='stable' else ['base','merge']
        for tag in tags:
            try:
                if mode in ['all','local','stable']:sequence(lab,tag,mode!='local')
                elif mode=='cuts':cuts(lab,tag)
                else:raise ValueError(mode)
            except Exception as e:
                errors.append(repr(e));emit(type='cell_error',tag=tag,error=repr(e),trace=traceback.format_exc())
        assert not errors,errors
    except Exception as e:emit(type='probe_error',error=repr(e),trace=traceback.format_exc());raise
    finally:lab.close()
