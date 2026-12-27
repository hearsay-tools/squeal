#!/usr/bin/python3
"""Observe this disposable fixture's own SSH stdio; never substitutes a runner."""
import os,sys,json,time,subprocess as sp,threading,pathlib as P
directory=P.Path(os.environ['PROBE_WIRE']);directory.mkdir(parents=True,exist_ok=True)
pid=os.getpid();pending={};runner=None;after_run=False;run_ended_at=0;lock=threading.Lock()
def log(**x):
    with open(directory/f'{pid}.jsonl','a') as f:f.write(json.dumps(dict(at_us=time.time_ns()//1000,pid=pid,runner=runner,**x))+'\n')
child=sp.Popen(['/usr/bin/ssh',*sys.argv[1:]],stdin=sp.PIPE,stdout=sp.PIPE)
log(event='open',command=sys.argv[1:])
def observe(line,direction):
    global runner,after_run,run_ended_at
    marker=b'\x01squeal-runner-host '
    if marker not in line:return
    line=line.split(marker,1)[1]
    try:x=json.loads(line)
    except Exception:return
    if not isinstance(x,dict):return
    method=x.get('m') or pending.get(x.get('id'))
    if direction=='to' and x.get('m'):pending[x.get('id')]=method
    if method=='start' and direction=='to':runner=x.get('a',[{}])[0].get('runner')
    if method=='run' and direction=='to':after_run=False
    if direction=='from' and method=='run' and 'r' in x:
        after_run=True;run_ended_at=time.time_ns()//1000
    log(event='wire',direction=direction,method=method,message=x if len(line)<16000 else dict(id=x.get('id'),m=x.get('m'),bytes=len(line)))
    arm=directory/'arm.json'
    try:config=json.loads(arm.read_text())
    except Exception:return
    if config.get('runner') not in [None,runner]:return
    stage=config['stage']
    hit=direction=='to' and ((stage=='listing' and method=='testFiles') or (stage=='run' and method=='run') or (stage=='save' and after_run and run_ended_at>config.get('armed_at_us',0) and method in ['testFiles','environment','coreEnvironment','recheck']))
    if not hit:return
    try:arm.unlink()
    except FileNotFoundError:return
    log(event='fault',stage=stage,action=config['action'],method=method)
    (directory/'hit.json').write_text(json.dumps(dict(at_us=time.time_ns()//1000,pid=pid,runner=runner,stage=stage,method=method)))
    if config['action']=='hold':
        end=time.monotonic()+30
        while time.monotonic()<end and not (directory/'release').exists():time.sleep(.01)
        log(event='released',stage=stage)
    elif stage=='run':
        def cut():time.sleep(.4);child.kill();log(event='cut',stage=stage)
        threading.Thread(target=cut,daemon=True).start()
    else:child.kill();log(event='cut',stage=stage)
def pump(source,destination,direction):
    rest=b''
    try:
        while True:
            chunk=os.read(source,65536)
            if not chunk:break
            rest+=chunk
            while b'\n' in rest:
                line,rest=rest.split(b'\n',1);observe(line,direction)
            destination.write(chunk);destination.flush()
    except (BrokenPipeError,OSError):pass
    finally:
        if direction=='to':
            try:destination.close()
            except Exception:pass
a=threading.Thread(target=pump,args=(0,child.stdin,'to'),daemon=True);a.start()
pump(child.stdout.fileno(),sys.stdout.buffer,'from')
code=child.wait();log(event='exit',code=code);sys.exit(code if code>=0 else 255)
