import json, os, sys,time,resource,subprocess as sp,statistics,hashlib,traceback
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'test/keys/program'))
from side import Side
T=Path(os.environ['TMPDIR']);links={'node_modules/vitest':(Path.cwd()/'node_modules/vitest').resolve()}
config={'package.json':'{"type":"module"}','vitest.config.mjs':"export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:3}};"}
files=config|{'lib.mjs':'export const add=x=>x+1;'}
for i in range(200): files[f't{i:03}.test.mjs']=f"import {{it,expect}} from 'vitest';import {{add}} from './lib.mjs';it('works{i}',()=>expect(add({i})).toBe({i+1}));"
def tool(w):return T/w/'squeal'
def side(w,where,docs):return Side(w,[str(tool(w))],where,docs,{}, {'GIT_NO_REPLACE_OBJECTS':'1'},links,ignored='out/\nnode_modules/\n')
def snapshot(s):
    keys={r['path']:r['key'] for r in s.rows('SELECT path,key FROM test_file_keys')}
    runs=s.rows('SELECT count(*) n FROM runs')[0]['n'];passes=s.rows("SELECT count(*) n FROM known_states WHERE outcome='pass'")[0]['n'];return keys,runs,passes
def digest(d):return hashlib.sha256(json.dumps(d,sort_keys=True).encode()).hexdigest()[:14]
def cpu():
    c=resource.getrusage(resource.RUSAGE_CHILDREN);return c.ru_utime+c.ru_stime

def cold(w,j):
    here=T/'normal';s=side(w,here,files)
    t0=time.monotonic();c0=cpu();p=sp.Popen([tool(w),'daemon',s.root],cwd=s.root,env=s.shell);time.sleep(.6)
    try:
        print('DAEMON',j,w,p.poll());assert p.poll()==None
        code=s.cli('run','tests','--wait','120000');print('END',j,w,s.log[-1][-260:]);wall=time.monotonic()-t0
    finally:
        s.stop();print('STOP',p.wait(timeout=20),s.log[-1][-100:])
    ct=cpu()-c0;keys,runs,passes=snapshot(s);print('COLD',j,w,'wall',round(wall,3),'cpu',round(ct,3),'keys',len(keys),digest(keys),'runs',runs,'pass',passes,'exit',code)
    if w=='base' and j==1:
        s.command=[str(tool('head'))];s.cli('start');time.sleep(2);print('WARMRUN',s.cli('run','tests','--wait','120000'),s.log[-1][-240:]);s.stop();k2,r2,p2=snapshot(s);print('WARM',len(k2),digest(k2),r2,p2,'newRuns',r2-runs,'keysEqual',keys==k2)
    here.rename(T/f'keep-{j}-{w}');return keys,wall,ct

def normal():
    for j in (1,2,3):
        pair={w:cold(w,j) for w in (['head','base'] if j==2 else ['base','head'])};a,b=pair['base'][0],pair['head'][0];print('PAIR',j,'same',sum(a[n]==b.get(n) for n in a),'diff',[(n,a[n],b.get(n)) for n in a if b.get(n)!=a[n]][:1])

def sibling():
    name='a.test.mjs';other='b.test.mjs';here=T/'same-folder'
    def body(a):return f"import {{it}} from 'vitest';import fs from 'node:fs';it('writes',()=>{{fs.appendFileSync('../marks','{a}');let f='out/p/{a}';fs.writeFileSync(f,'new');if(fs.readFileSync(f,'utf8')!='new')throw Error('wrong')}});"
    s=side('head',here,config|{name:body('a'),other:body('b')});(s.root/'out/p').mkdir(parents=True)
    def show(label):
        v=sp.run([tool('head'),'status','--json',name,other],cwd=s.root,env=s.shell,capture_output=True,text=True,timeout=10);status=json.loads(v.stdout)['selection'];keys,runs,passes=snapshot(s);print('SIBLING',label,'calls',(here/'marks').read_text(),'files',sorted(p.name for p in (s.root/'out/p').glob('*')),'Akey',keys.get(name),'runs',runs,'pass',passes,'status',status['testFiles'])
    try:
        s.cli('start');s.cli('run','tests','--wait','90000');time.sleep(.6);show('before')
        (s.root/other).write_text(body('c'));time.sleep(2);s.status([other]);time.sleep(2);show('other-test-wrote-c')
        (s.root/'out/p').rename(here/'removed');time.sleep(3);show('removed-folder')
    finally:s.stop()

def many():
    js="""const fs=require('node:fs');const t=process.hrtime.bigint(),cpu=process.cpuUsage();let done=0;for(let i=0;i<2000;i++){const f=`out/f${i}`;fs.writeFileSync(f,'1234567890123456');if(fs.readFileSync(f,'utf8')!=='1234567890123456')throw Error(f);done++}const end=process.hrtime.bigint(),c=process.cpuUsage(cpu);console.log(JSON.stringify({done,wall:Number(end-t)/1e6,cpu:(c.user+c.system)/1000,rss:process.resourceUsage().maxRSS,heap:process.memoryUsage().heapUsed}));"""
    for j in (1,2,3):
        for w in (['base','head','plain'] if j==2 else ['plain','head','base']):
            place=T/f'many-{w}-{j}';root=place/'project';log=place/'log';log.mkdir(parents=True);(root/'out').mkdir(parents=True);file=root/'a.test.cjs';file.write_text(js);env={'PATH':os.environ['PATH'],'TMPDIR':str(T)};opts=[]
            if w!='plain':
                env['SQUEAL_OBSERVE']=json.dumps({'root':str(root),'out':str(log),'file':str(file),'skip':[]});opts=['--require',str(T/w/'plugins/claude-code/dist/observe/recorder.cjs')]
            out=sp.check_output(['node',*opts,file],cwd=root,env=env,text=True);rs=[json.loads(line) for p in log.glob('*.ndjson') for line in p.read_text().splitlines()];print('MANY',j,w,out.strip(),'recorded',{k:sum(len(r.get(k,[])) for r in rs) for k in ['v','x','f','w']})
for f in [normal,many,sibling]:
    try:f()
    except Exception:traceback.print_exc();print('ERROR',f.__name__)
