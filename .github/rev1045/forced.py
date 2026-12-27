"""Run each real forced test separately; reject filters that execute no test."""
import json,os,pathlib,re,subprocess,sys,time
tag=sys.argv[1];root=pathlib.Path('head/rust');out=pathlib.Path('evidence')/tag;out.mkdir(parents=True,exist_ok=True)
names=['an_edit_during_a_poll_keeps_the_wait_and_the_hold','a_stop_asks_for_its_groups_again_after_a_withdrawal','withdrawal_during_publication_rejects_all_names']
errors=[]
for name in names:
    for iteration in range(5):
        args=['cargo','test','--locked','-j2','-p','squeal-daemon','--features','dev-harness','--lib',name,'--','--ignored','--test-threads=1','--nocapture']
        began=time.monotonic()
        try:
            p=subprocess.run(args,cwd=root,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=240)
            code,text=p.returncode,p.stdout
        except subprocess.TimeoutExpired as e:code,text=124,(e.stdout or b'').decode() if isinstance(e.stdout,bytes) else (e.stdout or '')
        log=out/f'{name}-{iteration}.txt';log.write_text(text)
        expected_failure=tag=='base' and name!=names[2]
        executed=bool(re.search(r'running 1 test\b',text))
        matched=executed and ((code==101) if expected_failure else (code==0))
        row=dict(tag=tag,test=name,iteration=iteration,args=args,exit=code,elapsed_s=time.monotonic()-began,executed_one=executed,expected_failure=expected_failure,matched=matched,log=log.name)
        print(json.dumps(row),flush=True)
        if not matched:errors.append(row)
assert not errors,errors
