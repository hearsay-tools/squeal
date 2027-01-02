import json, os, sys, pathlib, subprocess as sp,tempfile, time
P=pathlib.Path
root=P.cwd(); temp=P(os.environ['TMPDIR']); which,runner,case=sys.argv[1:4]; v=os.environ.get('NODEVER','26.13.0'); node=P(os.environ['NODEBIN'])
folder=P(tempfile.mkdtemp(prefix=which+'-'+case+'-',dir=temp)); repo=folder/'r'; repo.mkdir(); home=folder/'h'; home.mkdir(); os.chdir(repo)
bundle=(root if which=='head' else temp/(which+'-src'))/'plugins/claude-code/dist/cli/squeal.mjs'; sq=['node',str(bundle)] if which=='stable' else [str(temp/which)]
env=dict(HOME=str(home),TMPDIR=str(temp),PATH=f'{node}:/usr/bin:/bin',GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(bundle),NO_COLOR='1',GIT_CONFIG_NOSYSTEM='1',RAYON_NUM_THREADS='2')
def run(cmd,name):
 c=sp.run(cmd,env=env,capture_output=True,text=True,timeout=35); (folder/name).write_text(c.stdout); (folder/(name+'.err')).write_text(c.stderr);return c
cfg={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}
P('node_modules').mkdir(); P('out').mkdir(); P('out/old').write_text('old'); P('.gitignore').write_text('node_modules/\nout/\ncopy/\n'); P('package.json').write_text('{}');P('src.cjs').write_text('module.exports=true;'); name='a.test.cjs' if runner=='jest' else 'a.test.mjs'
pre='import fs from "node:fs"; import crypto from "node:crypto"; import {Worker} from "node:worker_threads"; import ok from "./src.cjs";'
if runner=='vitest':
 (P('node_modules')/'vitest').symlink_to(root/os.environ.get('VITEST','node_modules/vitest')); pre+='import {it,beforeAll} from "vitest";'; hand=['node','node_modules/vitest/vitest.mjs','run','--maxWorkers=2']; P('vitest.config.mjs').write_text('export default {test:{cache:false,include:["*.test.mjs"]}}')
elif runner=='node':
 cfg['nodeTest']=[{'name':'app','include':['*.test.mjs']}]; pre+='import {it,before as beforeAll} from "node:test";'; hand=['node','--test',name]
else:
 (P('node_modules')/'jest').symlink_to(temp/'j/node_modules/jest'); cfg['jest']=[{'name':'app','config':'jest.config.js'}]; P('jest.config.js').write_text("module.exports={testMatch:['**/*.test.cjs'],transform:{}};"); pre='const fs=require("fs"),crypto=require("crypto"),{Worker}=require("worker_threads"),ok=require("./src.cjs");';hand=['node','node_modules/jest/bin/jest.js','--runInBand']
P('squeal.config.json').write_text(json.dumps(cfg)); P('node_modules/peek').mkdir(); P('node_modules/peek/index.js').write_text('module.exports=()=>require("fs").readdirSync("out").filter(x=>x.startsWith("t-")).length');
make='const d=fs.mkdtempSync("out/t-");'; read='fs.writeFileSync(d+"/f","x");if(fs.readFileSync(d+"/f","utf8")!=="x")throw Error("read");if(fs.existsSync(d+"/missing"))throw Error("bad");';again='fs.mkdirSync("out",{recursive:true});'; before='';after=''; test=''; hook='';
if case=='nlink': test='fs.statSync("out").nlink>3'
if case=='glob': test='fs.globSync("t-*",{cwd:"out"}).length>1'
if case=='globa': test='(await Array.fromAsync(fs.promises.glob("out/t-*"))).length>1'
if case=='recursive': make='const d=fs.mkdtempSync("out/in/t-");'; P('out/in').mkdir();test='fs.readdirSync("out",{recursive:true}).filter(x=>x.startsWith("in/t-")&&!x.endsWith("/f")).length>1'
if case=='readdir': before=again;test='(await fs.promises.readdir("out")).length>2'
if case=='before': before='const names=fs.readdirSync("out");'+again;test='names.length>1'
if case=='dir': before='const dir=await fs.promises.opendir("out");';test='(await Array.fromAsync(dir)).length>2'
if case=='helper': before='const peek=(await import("peek")).default;'+again;test='peek()>1'
if case=='watch': before='const w=fs.watch("out",()=>{});';after='w.close();'
if case=='statfs':after='fs.statfsSync("out");'
if case=='realpath':after='fs.realpathSync("out");'
if case=='cp':after='fs.cpSync("out","copy",{recursive:true});const n=fs.readdirSync("copy").length;fs.rmSync("copy",{recursive:true});';test='n>2'
if case=='move':after='fs.renameSync("out","copy");const n=fs.readdirSync("copy").length;fs.renameSync("copy","out");';test='n>2'
if case=='thread':after='const n=await new Promise(r=>new Worker(`require("worker_threads").parentPort.postMessage(require("fs").readdirSync("out").length)`,{eval:true}).once("message",r));';test='n>2'
if case=='beforeAll':hook='let d;beforeAll(()=>{d=fs.mkdtempSync("out/t-");});';make='';test='fs.readdirSync("out").length>2'
if case=='setup':P('setup.mjs').write_text('import fs from "node:fs"; globalThis.d=fs.mkdtempSync("out/t-");');P('vitest.config.mjs').write_text('export default {test:{setupFiles:["./setup.mjs"],cache:false,include:["*.test.mjs"]}}');make='const d=globalThis.d;';test='fs.readdirSync("out").length>2'
if case=='uuid':make='const d="out/t-"+crypto.randomUUID();fs.mkdirSync(d);'
if case in ('mock','fixed','seed'):
 make={'mock':'crypto.randomUUID=()=>"01234567-0000-4000-abcd-000000000000";const d="out/t-"+crypto.randomUUID();','seed':'Math.random=()=>0.5; const d="out/t-"+Math.random();','fixed':'const d="out/t-12345678";'}[case]+'fs.mkdirSync(d);'
if case=='remember':before='const prev=fs.existsSync("out/latest")?fs.readFileSync("out/latest","utf8"):null;';after='fs.writeFileSync("out/latest",d);';test='prev&&fs.existsSync(prev)'
if case=='pair':P('b.test.mjs').write_text(pre+'it("writer",()=>{'+make+read+'});')
if case in ('root','rtree'):
 if case=='root':
  make='const d=fs.mkdtempSync("t-");';P('.gitignore').write_text('node_modules/\nt-*/\n');test='fs.readdirSync(".").filter(x=>x.startsWith("t-")).length>1'
 else: test='fs.readdirSync(".",{recursive:true}).filter(x=>x.startsWith("out/t-")&&!x.endsWith("/f")).length>1'
if case=='setupread':
 P('setup.mjs').write_text('import fs from "node:fs"; globalThis.n=fs.readdirSync("out").length;');P('vitest.config.mjs').write_text('export default {test:{setupFiles:["./setup.mjs"],cache:false,include:["*.test.mjs"]}}');test='globalThis.n>1'
if case in ('paircount','pairlate','pairbefore'):
 P('b.test.mjs').write_text(pre+'it("writer",async()=>{'+('await new Promise(r=>setTimeout(r,400));' if case=='pairlate' else '')+make+read+'});')
 if case=='pairbefore':before='const prev=fs.readdirSync("out").length;';test='prev>2'
 else:test='fs.readdirSync("out").length>3'
if case=='via':
 P('alias').symlink_to('out');before='fs.mkdirSync("alias",{recursive:true});';test='fs.readdirSync("alias").length>2'
if case=='symbol':
 before='const prev=fs.existsSync("out/latest")?fs.readlinkSync("out/latest"):null;';after='if(!prev)fs.symlinkSync(d.slice(4),"out/latest");';test='prev&&fs.existsSync("out/"+prev)'
if case in ('mode','bare','parent','modep','sharedparent'):
 P('out/deep').mkdir(); P('out/deep/old').write_text('old'); make='const d=fs.mkdtempSync("out/deep/new/t-");'
 before={'mode':'fs.mkdirSync("out/deep/new",{mode:0o700});','bare':'fs.mkdirSync("out/deep/new");','modep':'await fs.promises.mkdir("out/deep/new",{mode:0o700});','parent':'const first=fs.mkdirSync("out/deep/new",{recursive:true});if(!first)throw Error("leftover");','sharedparent':'const first=fs.mkdirSync("out/deep/new",{recursive:true});if(!first)throw Error("leftover");'}[case]
 if case=='sharedparent':
  P('b.test.mjs').write_text(pre+'it("writer",async()=>{await new Promise(r=>setTimeout(r,150));fs.mkdirSync("out/deep/new",{recursive:true});'+make+read+'});')
if case=='pointer':
 before='let prev;try{prev=fs.readFileSync("out/latest.txt","utf8");}catch{}';after='fs.writeFileSync("out/latest.txt",d);';test='prev&&fs.existsSync(prev)'
if case=='pointer2':
 before='let prev;try{prev=fs.readFileSync("../latest.txt","utf8");}catch{}';after='fs.writeFileSync("../latest.txt",d);';test='prev&&fs.existsSync(prev)'
body=pre+hook+'it("probe",async()=>{'+before+make+read+after+('if('+test+')throw Error("leftover");' if test else '')+'if(!ok)throw Error("edit");});';P(name).write_text(body)
for i,cmd in enumerate([['git','init','-q'],['git','add','.'],['git','-c','user.email=test@example.com','-c','user.name=probe','commit','-qm','initial']]): assert run(cmd,'git'+str(i)).returncode==0
print(folder.name,runner,v,flush=True)
def status(tag):
 c=run(sq+['status','--json','--wait','15000',name],tag);print(tag,c.returncode,c.stderr[-380:], 'dirs',len(list(P('out').glob('t-*'))),flush=True);return c.returncode
try:
 a=run(sq+['start'],'start');print(a.stdout[:140],a.stderr[:140]);code=status('status');
 if case=='edit' and code==0:
  P('src.cjs').write_text('module.exports=false;');status('edit');P(name).write_text(body.replace('if(!ok)','if(ok)'));status('recover');P(name).write_text(body.replace('"edit"','"second edit"'));status('second');
finally:run(sq+['stop'],'stop')
c=run(hand,'hand');print('hand',c.returncode,('leftover' in c.stdout+c.stderr),flush=True)
result=json.loads((folder/'status').read_text()).get('selection',{})
print('RESULT',which,runner,case,code,result.get('result'),result.get('reason'),c.returncode,('leftover' if 'leftover' in c.stdout+c.stderr else 'EEXIST' if 'EEXIST' in c.stdout+c.stderr else '-'))
if c.returncode: print((c.stderr+c.stdout)[:800])
if not result or (code==0 and c.returncode) or code==2: sys.exit(1)
