import collections,hashlib,json,os,pathlib,re,shutil,subprocess,time
shard=int(os.environ['REVIEW_PAIR_SHARD']);side=os.environ['REVIEW_NODE_SIDE'];runtime=os.environ['SQUEAL_NODE'] if side=='primary' else os.environ['SQUEAL_PEER_NODE']
# No wrapper or observer. Each unchanged compiled test binary calls Cargo's
# unchanged native executable at its original path; replace it between runs.
print('RAW_INTERLEAVE_BUILD '+json.dumps({v:hashlib.sha256(pathlib.Path(f'/tmp/review-{v}/squeal').read_bytes()).hexdigest() for v in ['base','head']}),flush=True)
print('RAW_INTERLEAVE_NODE '+subprocess.check_output([runtime,'--version'],text=True).strip(),flush=True)
totals={v:dict(runs=0,passed=0,failed=0,tests=collections.defaultdict(collections.Counter)) for v in ['base','head']}
for iteration in range(30):
    order=['base','head'] if (iteration+shard)%2==0 else ['head','base']
    for version in order:
        shutil.copy2(f'/tmp/review-{version}/squeal','target/debug/review-selected')
        os.replace('target/debug/review-selected','target/debug/squeal')
        assert pathlib.Path('target/debug/squeal').read_bytes()==pathlib.Path(f'/tmp/review-{version}/squeal').read_bytes()
        env=dict(os.environ,SQUEAL_NODE=runtime,PATH=str(pathlib.Path(runtime).parent)+':'+os.environ['PATH'])
        began=time.monotonic()
        p=subprocess.run([f'/tmp/review-{version}/cli-tests','daemon::another_ran::','--include-ignored','--nocapture','--test-threads=1'],env=env,capture_output=True,text=True,timeout=360)
        text=p.stdout+p.stderr;print(text,flush=True)
        assert 'no worktree Node executable' not in text,('runner bundle unavailable',version,iteration)
        t=totals[version];t['runs']+=1;t['failed' if p.returncode else 'passed']+=1
        results=re.findall(r'test daemon::another_ran::(\w+) \.\.\. (ok|FAILED)',text)
        assert len(results)==4,(version,iteration,results,text[-3000:])
        for name,state in results:t['tests'][name][state]+=1
        print('RAW_INTERLEAVE '+json.dumps(dict(node=side,shard=shard,iteration=iteration,version=version,exit=p.returncode,results=results,elapsed_ms=int((time.monotonic()-began)*1000))),flush=True)
print('RAW_INTERLEAVE_TOTAL '+json.dumps(dict(node=side,shard=shard,totals=totals),sort_keys=True),flush=True)
