import collections,json,os,pathlib,re,subprocess,time
shard=int(os.environ['REVIEW_PAIR_SHARD']);side=os.environ['REVIEW_NODE_SIDE'];runtime=os.environ['SQUEAL_NODE'] if side=='primary' else os.environ['SQUEAL_PEER_NODE']
observer=pathlib.Path('/tmp/review-1130-cli-observer.py');observer.chmod(0o700)
trace='/tmp/review-round2-observer.jsonl';pathlib.Path(trace).touch()
totals={v:dict(runs=0,passed=0,failed=0,tests=collections.defaultdict(collections.Counter)) for v in ['base','head']}
for iteration in range(30):
    order=['base','head'] if (iteration+shard)%2==0 else ['head','base']
    for version in order:
        env=dict(os.environ,SQUEAL_NODE=runtime,PATH=str(pathlib.Path(runtime).parent)+':'+os.environ['PATH'],SQUEAL_BIN=str(observer),REVIEW_ACTUAL_BIN=f'/tmp/review-{version}/squeal',REVIEW_VERSION=version,REVIEW_NODE_SIDE=side,REVIEW_PAIR_SHARD=str(shard),REVIEW_ITERATION=str(iteration),REVIEW_OBSERVER_LOG=trace)
        began=time.monotonic()
        p=subprocess.run([f'/tmp/review-{version}/cli-tests','daemon::another_ran::','--include-ignored','--nocapture','--test-threads=1'],env=env,capture_output=True,text=True,timeout=360)
        text=p.stdout+p.stderr;print(text,flush=True)
        t=totals[version];t['runs']+=1;t['failed' if p.returncode else 'passed']+=1
        results=re.findall(r'test daemon::another_ran::(\w+) \.\.\. (ok|FAILED)',text)
        assert len(results)==4,(version,iteration,results,text[-3000:])
        for name,state in results:t['tests'][name][state]+=1
        print('RAW_INTERLEAVE '+json.dumps(dict(node=side,shard=shard,iteration=iteration,version=version,exit=p.returncode,results=results,elapsed_ms=int((time.monotonic()-began)*1000))),flush=True)
print('RAW_INTERLEAVE_TOTAL '+json.dumps(dict(node=side,shard=shard,totals=totals),sort_keys=True),flush=True)
