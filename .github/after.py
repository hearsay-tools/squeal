"""An ignored input changes after the first look of a start and before its first listing ends."""
from w import *
import concurrent.futures as cf, traceback
O=T+"it('out',()=>expect(readFileSync('.build/out.txt','utf8')).toBe('1'));\n"
def daemon_pids(s):
    out=[]
    for d in Path('/proc').iterdir():
        if d.name.isdigit():
            try: env=(d/'environ').read_bytes(); cmd=(d/'cmdline').read_bytes()
            except OSError: continue
            if b'HOME='+str(s.home).encode()+b'\0' in env and b'daemon' in cmd: out.append((int(d.name),cmd[:120]))
    return out
def case(a):
    label,kind=a
    try:
        s=World('after'+kind,{'test/out.test.mjs':O,'test/list.test.mjs':LIST.replace("'data'","'out'"),'test/plain.test.mjs':T+"it('p',()=>{});\n",'.build/out.txt':'1','out/one':''},dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False)),label=label)
        s.put('.gitignore','node_modules/\nout/\n.build/\n')
        hold=s.b/'hold'
        s.put('vitest.config.mjs',f"import {{existsSync}} from 'node:fs'; while(existsSync('{hold}')) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,50);\nexport default {{ test: {{ include: ['test/**/*.test.mjs'], maxWorkers: 3 }} }};\n")
        s.g('add','-A'); s.g('rm','-rq','--cached','.build','out',w=0) if False else None; s.g('commit','-qm','cfg')
        s.start(); want={'test/out.test.mjs':'pass','test/list.test.mjs':'pass','test/plain.test.mjs':'pass'}
        log('SEED',label,kind,s.until(want,60),s.store(),'tracked',s.g('ls-files'))
        time.sleep(1); s.sq('stop'); time.sleep(.5); hold.write_text('')
        s.start(); time.sleep(3)
        log('HELD',label,kind,'store',s.store(),'marks',s.q("select key from meta where key like '%unlooked%'"),'|',s.sq('status')[1][:400].replace('\n',' / '))
        t=time.monotonic()
        if kind=='content': s.put('.build/out.txt','2')
        if kind=='name': s.put('out/two','')
        if kind=='tracked': s.put('test/plain.test.mjs',T+"it('p',()=>{throw Error('x')});\n")
        f={'content':'test/out.test.mjs','name':'test/list.test.mjs','tracked':'test/plain.test.mjs'}[kind]
        seen=[]
        while time.monotonic()-t<40:
            seen.append((round(time.monotonic()-t,1),s.store().get(f)))
            if len(seen) in (3,20): log('ASK',label,kind,round(time.monotonic()-t,1),'plain',s.sq('status')[1][:330].replace('\n',' / '),'named',s.named(f),'why',s.sq('why',f)[1][:200].replace('\n',' / '))
            time.sleep(1)
        changes=[x for i,x in enumerate(seen) if i==0 or seen[i-1][1]!=x[1]]
        log('HELD 40 s',label,kind,changes)
        hold.rename(s.b/'released'); t=time.monotonic()
        while s.store().get(f)=='pass' and time.monotonic()-t<60: time.sleep(.05)
        log('RELEASED',label,kind,'old pass gone after',round(time.monotonic()-t,2),s.store().get(f))
        log('END',label,kind,s.until({f:'fail'},60),s.store())
    except Exception: traceback.print_exc(); raise
    finally: s.sq('stop')
with cf.ThreadPoolExecutor(3) as p: list(p.map(case,[(l,k) for k in ('content','name','tracked') for l in ('head','base','stable')]))
