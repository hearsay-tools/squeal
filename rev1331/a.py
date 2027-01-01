import f
from f import *
from concurrent.futures import ThreadPoolExecutor

def keys(r):
    # Reproduce each CI key both on its original closure and after the
    # consumer learns one dynamic import. Files of each kind are disjoint.
    raw={x['key'] for files in f.ci.values() for x in files.values()}
    envhash=r.one('select environment from import_rekeys where path=? and worktree_id=?',name(0),uid(r.x))
    def blob(s):
        data=s.encode();return hashlib.sha1(f'blob {len(data)}\0'.encode()+data).hexdigest()
    widened=set();plain=set();first=[]
    for i in range(N):
        t=f.ci[0][name(i)]; kp=t['keyParts']; parts=['squeal-check-key/2',envhash,t['project'],t['path'],kp['dependencies']]
        if kp['runtime']:parts.append(kp['runtime'])
        start=json.dumps(parts,separators=(',',':'))+'\0';p=f'p{i}.mjs';d=f'd{i}.mjs';
        def calc(names):
            mat=start+''.join(a+'\0'+blob(s)+'\0' for a,s in sorted(names))
            return hashlib.sha256(mat.encode()).hexdigest()
        entries=[("package.json",'{"name":"fixture","private":true}'),(p,'export default 1;\n'),(name(i),test(i))]
        found=calc(entries);k=r.key(r.x,i)
        if found!=k:first.append((i,found,k))
        plain.add(k); widened.add(calc(entries+[(d,'export default 1;\n')]))
    if first: print('KEY_MISMATCH',first[:1],len(first))
    if r.v=='head' and r.dir.name=='head0':
        print('ALLKEYS '+json.dumps([list(raw),list(plain|widened|raw)]))
    return raw,plain|widened|raw

def steps(seed):
    rnd=random.Random(seed); ids=rnd.sample(range(35),8)
    blocks=[['red','hand'],['learn','stash'],['learnFail','checkout'],['depFail','depRestore'],['learnPeer','hand'],['learn2','restart','checkout'],['depOk','commit','switchBack','switchAgain'],['learn3','commit2','switchPeer','switchPeerAgain'],['newCI','fixCI','restoreCI','returnCI']]
    # commits on dedicated branches; new CI always returns to pre-switch branch
    rnd.shuffle(blocks);return [(op,ids[b%8]) for b,block in enumerate(blocks) for op in block]

def sequence(seed,v):
    with Clone(v,v+str(seed)) as r:
        x,y=r.ws; raw,allowed=keys(r); idx=0; mismatches=[]; trace=[]; active=x; exact=[]; items=[]; total=[]; counts=[]; tags=[]; missing=0; faults=0; known=0; full=0; seen=set()
        for step,(op,i) in enumerate(steps(seed)):
            if op in ('red','learn','learnFail','depFail','learnPeer','learn2','depOk','learn3','newCI'):
                active=y if op in ('learnPeer','learn3') else x
            w=active; path=w/name(i);dep=w/f'p{i}.mjs';t0=now()
            if op in ('red','learn','learnFail','learnPeer','learn2','learn3'):
                path.write_text(test(i,op in ['red','learnFail'],op!='red'))
            elif op=='hand':path.write_text(test(i))
            elif op=='stash':git(w,'stash','push','-q')
            elif op=='checkout':git(w,'checkout','--',path.name)
            elif op=='depFail':dep.write_text('export default 0;\n')
            elif op=='depRestore':dep.write_text('export default 1;\n')
            elif op=='depOk':dep.write_text('export default 1; // local\n')
            elif op=='restart':
                for z in [y,x]:r.stop(z)
                for z in [x,y]:r.start(z)
            elif op in ('commit','commit2'):
                git(w,'switch','-qc','side'+w.name);git(w,'commit','-qam','local')
            elif op in ('switchBack','switchPeer'):git(w,'switch','-q','first' if w==x else 'peer')
            elif op in ('switchAgain','switchPeerAgain'):git(w,'switch','-q','side'+w.name)
            elif op=='newCI':
                before=git(x,'branch','--show-current');git(x,'switch','-q','main')

            elif op=='fixCI':(x/name(40)).write_text(test(40))
            elif op=='restoreCI':git(x,'checkout','--',name(40))
            elif op=='returnCI':git(x,'switch','-q',before)
            else:raise Exception(op)
            targets=[40,41] if op in ('newCI','returnCI') else [40] if op in ('fixCI','restoreCI') else [i]
            report=json.loads(r.s(w,'status','--wait','12000',*[name(j) for j in targets],'--json',ok=(0,1,3)))
            if op=='newCI':wait(lambda:r.one("select count(*) from imports where json_extract(header,'$.commit')=?",f.b))
            if seed==0:print('STEP',v,op,report.get('wait'),report.get('testFileCounts'),report.get('revision'))
            sleep(max(0,.85-(now()-t0)))
            # After path demand on the edited test only, wait for the running or
            # queued tests, not for a pass and not for agreement with the oracle.
            for z in r.ws:
                out=json.loads(r.s(z,'status','--wait','5000','--json',ok=(0,1,3)))
                counts0=out['testFileCounts']; full+=counts0['current']
                if counts0['current']!=N:print('NONCURRENT',seed,v,op,z.name,counts0)
            for z in r.ws:
                expected=fresh(z); actual=r.states(z); known+=len(actual);bad=compare(actual,expected)
                if bad:
                    print('DIFF',seed,v,step,op,z.name,bad); mismatches.extend([(op,z.name,bad)])
                if expected.get(name(40))=='fail' and seed==0 and op=='newCI' and z==x:
                    fake=actual.copy();fake[name(40)]='pass';planted=compare(fake,expected);print('PLANT',v,planted);faults+=len(planted)
                if not str(r.origin(z,39)).startswith('import:'): print('SENTINEL',v,seed,op,z.name,r.origin(z,39))
            runs=r.local();new=runs[idx:];idx=len(runs);ex=sum(k in raw for _,_,fn,k in new); same=sum(k in allowed for _,_,fn,k in new)
            for rid,files in r.Q('select id,test_files from runs order by started_at'):
                if rid not in seen:
                    print('SEL '+json.dumps([v,seed,step,json.loads(files)],separators=(',',':')));seen.add(rid)
            if seed==0 and new:print('KEYS '+json.dumps([v,seed,step,new]))
            exact.append(ex);items.append(same);total.append(len(new));tags.append(op)
            if new:trace.append((op,[(fn,k[:7],k in allowed) for _,_,fn,k in new]))
        selected=sum(len(json.loads(t)) for (t,) in r.Q('select test_files from runs'))
        print('SEQ '+json.dumps(dict(seed=seed,v=v,steps=len(tags),ops=tags,raw=exact,same=items,local=total,selected=selected,n=idx,states=known,current=full,bad=len(mismatches),takes=r.takes(),planted=faults,trace=trace),separators=(',',':')))
        return len(mismatches)

def main():
    with tempfile.TemporaryDirectory(dir=TMP,prefix='rv') as d:
        make(Path(d));failed=0
        with ThreadPoolExecutor(2) as pool:
            for seed in range(12):
                both=[pool.submit(sequence,seed,v) for v in ('base','head')]
                for fut in both:
                    try:failed+=fut.result()
                    except Exception:traceback.print_exc();failed+=10000
                if failed>=10000: break
        print('FIN A',failed)
if __name__=='__main__':main()
