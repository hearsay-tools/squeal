import json, os, pathlib, re, shutil, subprocess

root=pathlib.Path.cwd()
out=root/'results';out.mkdir(exist_ok=True)
seeds='26,48,264,273,423,484,738,754,823,828,920,925,947,1017,513'
bins={}
for side in ['base','head']:
    subprocess.run(['python3','bench/review-1150/prepare.py',side],check=True)
    messages=pathlib.Path(os.environ['RUNNER_TEMP'])/f'build-{side}.jsonl'
    with messages.open('w') as f,(out/f'build-{side}.log').open('w') as err:
        subprocess.run(['cargo','test','--locked','-j','6','--features','squeal-daemon/dev-harness','-p','squeal-daemon','--lib','--no-run','--message-format=json'],cwd=root/'rust',stdout=f,stderr=err,check=True)
    for line in messages.read_text().splitlines():
        try:m=json.loads(line)
        except ValueError:continue
        if m.get('reason')=='compiler-artifact' and m.get('executable') and m['target']['name']=='squeal_daemon':
            exe=pathlib.Path(os.environ['RUNNER_TEMP'])/f'probe-{side}'
            shutil.copy2(m['executable'],exe);bins[side]=exe
    assert side in bins

for mode in ['old','pinned']:
    children=[]
    for side in ['base','head']:
        env=dict(os.environ)
        if mode=='old':env.update(REVIEW_SEEDS=seeds,REVIEW_DUMP_ROWS='1')
        else:env.update(REVIEW_SERIES='1024',REVIEW_PINNED_WRITER='1')
        f=(out/f'{mode}-{side}.log').open('w')
        p=subprocess.Popen([str(bins[side]),'review_a_random_oracle','--test-threads=1','--nocapture'],stdout=f,stderr=subprocess.STDOUT,env=env)
        children.append((side,p,f))
    for side,p,f in children:
        code=p.wait();f.close();print(f'RUN mode={mode} side={side} exit={code}',flush=True)
        assert code==0,(mode,side,code)

def rows(text):
    found={}
    for seed,at,table,data in re.findall(r'ROW A seed=(\d+) at=(\w+) table=(\w+) data=(.+)',text):
        row=json.loads(data);found.setdefault((seed,at,table),{})[tuple(row[:-1])]=row[-1]
    return found

logs={side:(out/f'old-{side}.log').read_text() for side in ['base','head']}
data={side:rows(text) for side,text in logs.items()}
for side,text in logs.items():
    clean=re.findall(r'CLEAN A seed=(\d+) orphan_imports=(\d+) orphan_environments=(\d+)',text)
    assert len(clean)==15
    assert all(i=='0' and e=='0' for _,i,e in clean),(side,clean)
    print(f'CLEAN old {side}: all 15 seeds have zero orphan imports and zero orphan environments')

for seed in seeds.split(','):
    for table in ['imports','environments']:
        a=data['base'].get((seed,'final',table),{});b=data['head'].get((seed,'final',table),{})
        for side,only,own,other in [('base',a.keys()-b.keys(),a,b),('head',b.keys()-a.keys(),b,a)]:
            for row in sorted(only):
                # Environment association may be absent, but its imported walks carry their own owners.
                import_owners=[]
                if table=='environments':
                    import_owners=[{'key':r[2],'owners':owners} for r,owners in data[side].get((seed,'final','imports'),{}).items() if r[0]==row[0] and r[3]==row[1]]
                print('FINAL DIFFERENCE '+json.dumps({'seed':seed,'table':table,'only':side,'row':row,'owners':own[row],'import_owners':import_owners}))
                assert side!='base',f'head lacks final row: {seed} {row}'
    choices={side:dict(re.findall(rf'CHOICE A seed={seed} step=(\d+) chosen=(.+)',logs[side])) for side in ['base','head']}
    changes=[{'step':step,'base':v,'head':choices['head'].get(step)} for step,v in choices['base'].items() if v!=choices['head'].get(step)]
    if seed!='513':assert changes,seed
    print('CHOICE DIFFERENCES '+json.dumps({'seed':seed,'choices':changes}))

for step in range(37,46):
    a=data['base'][('513',str(step),'imports')];b=data['head'][('513',str(step),'imports')]
    missing=[{'row':r,'owners':a[r]} for r in sorted(a.keys()-b.keys())]
    print('FEWER STEP '+json.dumps({'seed':513,'step':step,'base_count':len(a),'head_count':len(b),'base_only':missing,'head_only':[{'row':r,'owners':b[r]} for r in sorted(b.keys()-a.keys())]}))
    assert all(x['owners']=='' for x in missing),'head removed a named row'

digests={}
for side in ['base','head']:
    txt=(out/f'pinned-{side}.log').read_text()
    digests[side]=dict(re.findall(r'FINAL A seed=(\d+) sha=(\w+)',txt))
    clean=re.findall(r'CLEAN A seed=(\d+) orphan_imports=(\d+) orphan_environments=(\d+)',txt)
    assert len(digests[side])==len(clean)==1024
    assert all(i=='0' and e=='0' for _,i,e in clean),(side,clean)
assert digests['base']==digests['head'],'pinned writer final rows differ'
print('FINAL pinned: 1024/1024 exact digests equal; all named rows present at every step; all final orphan counts zero',flush=True)

env={**os.environ,'REVIEW_MUTATIONS':'data-version,closure-nonce'}
with (out/'D-fixed.jsonl').open('w') as f:
    subprocess.run(['python3','bench/review-1150/mutate.py'],env=env,stdout=f,check=True)
print((out/'D-fixed.jsonl').read_text(),flush=True)
