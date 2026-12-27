"""Each cut starts from its own proven baseline and an explicit run request."""
from full import *

def isolated_cut(lab,tag,stage):
    f=Mixed(lab,tag,'cut-'+stage,True,count=2)
    try:
        assert f.cli('start')['code']==0
        f.hook('session-start');status,files=f.settle('pass',240)
        f.hook();f.compare('baseline',status,files,[])
        if stage=='run':assert lab.ssh('touch '+shlex.quote(f.gate))['code']==0
        arm(f,stage,'cut');f.edit(False,'isolated-'+stage)
        hooks=[f.hook()]
        forced=f.cli('run','--all','--force')
        emit(type='cut-demand',tag=tag,stage=stage,command=forced)
        # A cut can invalidate the checkpoint before this command answers.
        # The observed fault below and all restored plain comparisons remain
        # mandatory; a failed command alone establishes no successful cut.
        assert forced['code'] in [0,1],forced
        end=time.monotonic()+90
        while time.monotonic()<end and not (f.wire/'hit.json').exists():
            hooks.append(f.hook());f.snapshot();time.sleep(.5)
        hit=await_hit(f,1)
        time.sleep(2);during=f.snapshot();hooks.append(f.hook('stop'))
        assert lab.ssh('rm -f '+shlex.quote(f.gate))['code']==0
        retry=f.cli('retry','v/t0.test.mjs','--reason','environment')
        hooks.append(f.hook());status,files=f.settle('fail',240)
        f.drain(hooks,False);f.compare(stage+'-restored-fail',status,files,hooks)
        emit(type='cut',tag=tag,stage=stage,hit=hit,during=during,retry=retry,restored_at_us=time.time_ns()//1000)
        f.edit(True,'isolated-repair-'+stage);hooks=[f.hook()]
        status,files=f.settle('pass',240);f.drain(hooks,True)
        f.compare(stage+'-repaired',status,files,hooks)
        emit(type='executed-isolated-cut',tag=tag,stage=stage,cells=3,file_comparisons=24,expected=24)
    finally:f.finish()

if __name__=='__main__':
    lab=Lab();errors=[]
    try:
        for tag in ['base','merge']:
            for stage in ([sys.argv[1]] if len(sys.argv)>1 else ['listing','run','save']):
                try:isolated_cut(lab,tag,stage)
                except Exception as e:
                    errors.append(repr(e));emit(type='cell_error',tag=tag,stage=stage,error=repr(e),trace=traceback.format_exc())
        assert not errors,errors
    finally:lab.close()
