import json,os,pathlib,subprocess,time
root=pathlib.Path('.');side=os.environ['REVIEW_SIDE'];runtime=os.environ['SQUEAL_NODE'] if side=='primary' else os.environ['SQUEAL_PEER_NODE']
env=dict(os.environ,SQUEAL_NODE=runtime,PATH=str(pathlib.Path(runtime).parent)+':'+os.environ['PATH'])
command=['cargo','test','--locked','-j','6','-p','squeal-cli','--test','cli','daemon::another_ran::','--','--include-ignored','--nocapture','--test-threads=1']
for repeat in range(20):
    began=time.monotonic();result=subprocess.run(command,env=env,capture_output=True,text=True,timeout=240)
    text=result.stdout+result.stderr
    print(text,flush=True)
    print(f'RAW_HOOKS node={side} repeat={repeat} exit={result.returncode} elapsed_ms={int((time.monotonic()-began)*1000)}',flush=True)
    if result.returncode:raise SystemExit(result.returncode)
print(f'RAW_HOOKS_TOTAL node={side} repeats=20 passed=20 failed=0',flush=True)
