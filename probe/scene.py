"""One scene: a fresh repository, the program's answer, then the same test by hand.
usage: scene.py <head|base|stable> <vitest|vitest4|jest> <case>..."""
import json, os, pathlib, shutil, subprocess as sp, sys, tempfile, time, concurrent.futures as cf
P = pathlib.Path
T = P(os.environ['TMPDIR']); NODE = P(os.environ['NODEBIN'])
PRE = ('import fs from "node:fs"; import path from "node:path"; import crypto from "node:crypto"; '
       'import { Worker } from "node:worker_threads"; import { it, expect, beforeAll, afterAll, vi } from "vitest"; import ok from "./src.cjs";\n')
JPRE = 'const fs=require("fs"),path=require("path"),crypto=require("crypto"),{Worker}=require("worker_threads"),ok=require("./src.cjs");\n'
MAKE = 'const d=fs.mkdtempSync("out/t-");'
READ = 'fs.writeFileSync(d+"/f","x");if(fs.readFileSync(d+"/f","utf8")!=="x")throw Error("read");if(fs.existsSync(d+"/missing"))throw Error("bad");'
LEFT = lambda cond: f'if({cond})throw Error("leftover");'
S = {}
def scene(name, before='', make=MAKE, read=READ, after='', top='', **more):
    S[name] = dict(before=before, make=make, read=read, after=after, top=top, **more)
# The gain, and controls that have to be refused.
scene('gain'); scene('gaincov', coverage=True)
scene('gainsetupmk', files={'setup.mjs': 'import fs from "node:fs"; fs.mkdirSync("out",{recursive:true});'}, config='setupFiles:["./setup.mjs"]')
scene('gainuuid', make='const d="out/t-"+crypto.randomUUID();fs.mkdirSync(d);')
scene('gainimport', after='fs.writeFileSync(d+"/m.mjs","export default 1");if((await import(path.resolve(d,"m.mjs"))).default!==1)throw Error("m");')
scene('list', after=LEFT('fs.readdirSync("out").length>2'))
scene('nlink', after=LEFT('fs.statSync("out").nlink>3'))
scene('edit', edit=True)
# The same run twice, other ways to see.
scene('retry', options='{retry:2},', before='globalThis.n=(globalThis.n??0)+1;', after='if(globalThis.n<2)throw Error("first");' + LEFT('fs.readdirSync("out").length>3'))
scene('retryblind', options='{retry:2},', before='globalThis.n=(globalThis.n??0)+1;', after='if(globalThis.n<2)throw Error("first");')
scene('hooks', top='let n;beforeAll(()=>{n=fs.statSync("out").nlink;});', after=LEFT('n>2'))
scene('afterall', top='afterAll(()=>{if(fs.readdirSync("out").length>2)throw Error("leftover");});')
scene('topstat', top='const n=fs.statSync("out").nlink;', after=LEFT('n>2'))
scene('setupstat', files={'setup.mjs': 'import fs from "node:fs"; globalThis.n=fs.statSync("out").nlink;'}, config='setupFiles:["./setup.mjs"]', after=LEFT('globalThis.n>2'))
scene('globalsetup', files={'gs.mjs': 'import fs from "node:fs"; export default ()=>{process.env.LEFT=String(fs.readdirSync("out").length)};'}, config='globalSetup:["./gs.mjs"]', after=LEFT('Number(process.env.LEFT)>1'))
scene('configlist', configpre='import fs from "node:fs"; const n=fs.readdirSync("out").length;', config='env:{LEFT:String(n)}', after=LEFT('Number(process.env.LEFT)>1'))
scene('metaglob', make='const d=fs.mkdtempSync("out/t-");fs.writeFileSync(d+"/g.mjs","export default 1");', after=LEFT('Object.keys(import.meta.glob("./out/t-*/g.mjs")).length>0'))
# A second file in one process.
SH = {'shared.mjs': 'import fs from "node:fs"; export const n=fs.readdirSync("out").length;'}
TWO = 'import {it} from "vitest"; import {n} from "./shared.mjs"; it("first",()=>{if(n>99)throw Error("x");});'
scene('shared', files={**SH, 'aa.test.mjs': TWO}, config='isolate:false,fileParallelism:false', top='import {n} from "./shared.mjs";', after=LEFT('n>1'), all=True)
scene('sharediso', files={**SH, 'aa.test.mjs': TWO}, top='import {n} from "./shared.mjs";', after=LEFT('n>1'), all=True)
scene('sharedglobal', files={'aa.test.mjs': 'import fs from "node:fs";import {it} from "vitest";it("first",()=>{globalThis.seen=fs.readdirSync("out").length;});'}, config='isolate:false,fileParallelism:false', after=LEFT('globalThis.seen>1'), all=True)
scene('pairlist', files={'aa.test.mjs': 'import fs from "node:fs";import {it} from "vitest";it("first",()=>{if(fs.readdirSync("out").length>2)throw Error("leftover");});'}, config='fileParallelism:false', all=True)
# Names passed on.
scene('snapshot', after='expect(d).toMatchSnapshot();')
scene('filesnapshot', after='await expect(d).toMatchFileSnapshot("out/snap.txt");')
scene('env', before='const prev=process.env.PREV;', after='process.env.PREV=d;' + LEFT('prev&&fs.existsSync(prev)'))
scene('textin', before='const prev=fs.existsSync("out/latest")?fs.readFileSync("out/latest","utf8"):"";', after='await fs.promises.writeFile("out/latest",d);' + LEFT('prev&&fs.existsSync(prev)'))
scene('handle', before='const prev=fs.existsSync("out/latest")?fs.readFileSync("out/latest","utf8"):"";const h=await fs.promises.open("out/latest","a+");', after='await h.appendFile(d);await h.close();' + LEFT('prev'))
scene('stream', before='const prev=fs.existsSync("out/latest");', after='await new Promise(r=>fs.createWriteStream("out/latest").end(d,r));' + LEFT('prev'))
scene('nmcache', setup='node_modules/.cache', before='const prev=fs.existsSync("node_modules/.cache/latest")?fs.readFileSync("node_modules/.cache/latest","utf8"):"";', after='fs.writeFileSync("node_modules/.cache/latest",d);' + LEFT('prev&&fs.existsSync(prev)'))
scene('nmcachefixed', setup='node_modules/.cache', make='', read='', before='const prev=fs.existsSync("node_modules/.cache/latest");', after='fs.writeFileSync("node_modules/.cache/latest","1");' + LEFT('prev'))
scene('nmlink', link={'node_modules/pkg': '../out'}, after=LEFT('fs.readdirSync("node_modules/pkg").length>2'))
scene('sqlite', before='const {DatabaseSync}=process.getBuiltinModule("node:sqlite");const db=new DatabaseSync("out/db.sqlite");db.exec("create table if not exists t(x)");const c=db.prepare("select count(*) c from t").get().c;', after='db.prepare("insert into t values(?)").run(d);db.close();' + LEFT('c>0'))
scene('sqlitefixed', make='', read='', before='const {DatabaseSync}=process.getBuiltinModule("node:sqlite");const db=new DatabaseSync("out/db.sqlite");db.exec("create table if not exists t(x)");const c=db.prepare("select count(*) c from t").get().c;', after='db.exec("insert into t values(1)");db.close();' + LEFT('c>0'))
# Links.
scene('linkuuid', link={'tmp': 'out'}, make='const d="tmp/"+crypto.randomUUID();fs.mkdirSync(d);', after=LEFT('fs.statSync("out").nlink>3'))
scene('linkuuidlist', link={'tmp': 'out'}, make='const d="tmp/"+crypto.randomUUID();fs.mkdirSync(d);', after=LEFT('fs.readdirSync("out").length>2'))
scene('linktemp', link={'tmp': 'out'}, make='const d=fs.mkdtempSync("tmp/t-");', after=LEFT('fs.statSync("out").nlink>3'))
scene('linkoutward', after='fs.symlinkSync("..",d+"/up");' + LEFT('fs.readdirSync(d+"/up").length>2'))
# Parents.
scene('chdirlist', config='pool:"forks"', after='process.chdir("out");const c=fs.readdirSync(".").length;process.chdir("..");' + LEFT('c>2'))
scene('chdirmine', config='pool:"forks"', after='const w=process.cwd();process.chdir(d);const c=fs.readdirSync("..").length;process.chdir(w);' + LEFT('c>2'))
scene('cpparent', after='fs.cpSync("out",d+"/all",{recursive:true,filter:(s)=>!s.endsWith("/all")});' + LEFT('fs.readdirSync(d+"/all").length>2'))
scene('renameparent', after='fs.renameSync("out","moved");const c=fs.readdirSync("moved").length;fs.renameSync("moved","out");' + LEFT('c>2'))
scene('child', after='const {execFileSync}=process.getBuiltinModule("child_process");' + LEFT('String(execFileSync("/bin/ls",["out"])).trim().split("\\n").length>2'))
scene('childenv', after='const {execFileSync}=process.getBuiltinModule("child_process");' + LEFT('String(execFileSync("/bin/sh",["-c","ls out | wc -l"],{env:{}})).trim()>2'))
scene('thread', after='const c=await new Promise(r=>new Worker(`require("worker_threads").parentPort.postMessage(require("fs").readdirSync("out").length)`,{eval:true}).once("message",r));' + LEFT('c>2'))
scene('glob', after=LEFT('fs.globSync("out/t-*").length>1'))
scene('watch', after='const w=fs.watch("out",{recursive:true});w.close();')
scene('urllist', after=LEFT('fs.readdirSync(new URL("./out",import.meta.url)).length>2'))
scene('jsdomurl', config='environment:"jsdom"', after=LEFT('fs.readdirSync(new URL("./out",import.meta.url)).length>2'))
scene('happyurl', config='environment:"happy-dom"', after=LEFT('fs.readdirSync(new URL("./out",import.meta.url)).length>2'))
scene('vmlist', config='pool:"vmThreads"', after=LEFT('fs.statSync("out").nlink>3'))
scene('threadslist', config='pool:"threads"', after=LEFT('fs.statSync("out").nlink>3'))
scene('threadsgain', config='pool:"threads"')
# Names that are not by chance.
scene('mockuuid', before='vi.spyOn(crypto,"randomUUID").mockReturnValue("01234567-0000-4000-abcd-000000000000");', make='const d="out/t-"+crypto.randomUUID();fs.mkdirSync(d);')
scene('mocktemp', before='vi.spyOn(fs,"mkdtempSync").mockImplementation((p)=>{fs.mkdirSync(p+"fixed");return p+"fixed";});')
scene('seed', before='vi.spyOn(Math,"random").mockReturnValue(0.5);', make='const d="out/t-"+Math.random();fs.mkdirSync(d);')
scene('uuidpart', make='const id=crypto.randomUUID();const d="out/run/"+id;fs.mkdirSync("out/run");fs.mkdirSync(d);')
scene('uuidrec', make='const d="out/run/"+crypto.randomUUID();if(!fs.mkdirSync(d,{recursive:true}).endsWith("run"))throw Error("leftover");')
scene('uuidrecplain', make='const d="out/run/"+crypto.randomUUID();fs.mkdirSync(d,{recursive:true});', times=2)
# Not an ignored folder.
scene('visible', make='const d=fs.mkdtempSync("fix/t-");', setup='fix', keep='fix/keep')
scene('visiblelist', make='const d=fs.mkdtempSync("fix/t-");', setup='fix', keep='fix/keep', after=LEFT('fs.statSync("fix").nlink>3'))
scene('visibletest', make='const d=fs.mkdtempSync("fix/t-");fs.writeFileSync(d+"/x.test.mjs","import {it} from \'vitest\';it(\'x\',()=>{throw Error(\'leftover\')})");', setup='fix', keep='fix/keep')
# Afterwards.
CLEAN = 'fs.rmSync(d,{recursive:true});'
scene('rmparent', later='rm'); scene('rmparentclean', after=CLEAN, later='rm')
scene('tree2', later='tree'); scene('tree2clean', after=CLEAN, later='tree')
scene('tree2out', later='treeout')

# Round two: the folder around the left one, and the cases of the coordinator.
DEEP = 'const d=fs.mkdtempSync("out/a/b/t-");'
UUID = 'const d="out/"+crypto.randomUUID();fs.mkdirSync(d);'
OWNREAD = 'fs.appendFileSync(d+"/f","x");if(fs.readdirSync(d).length!==1)throw Error("read");if(fs.existsSync(d+"/missing"))throw Error("bad");'
for end, l in (('rm', 'rm'), ('tree', 'tree')):
    scene('uuid-' + end, make=UUID, later=l); scene('append-' + end, read=OWNREAD, later=l)
    scene('appendclean-' + end, read=OWNREAD, after=CLEAN, later=l)
    scene('deep-' + end, make=DEEP, setup='out/a/b', later=l)
    scene('link-' + end, link={'tmp': 'out'}, make='const d=fs.mkdtempSync("tmp/t-");', later=l)
    scene('own-' + end, before='fs.mkdirSync("out/new",{recursive:true});', make='const d=fs.mkdtempSync("out/new/t-");', times=2, later=l)
    scene('guard-' + end, before='if(!fs.existsSync("out"))fs.mkdirSync("out");', later=l)
    scene('recursive-' + end, before='fs.mkdirSync("out",{recursive:true});', later=l)
scene('deep-rmlast', make=DEEP, setup='out/a/b', later='rm:out/a/b'); scene('deep-rmmid', make=DEEP, setup='out/a/b', later='rm:out/a')
scene('file', later='file')
scene('stay', later='stay'); scene('stay-deep', make=DEEP, setup='out/a/b', later='stay'); scene('stay-uuid', make=UUID, later='stay')
scene('stay-root', make='const d=fs.mkdtempSync("t-");', ignore='/t-*/\n', later='stay')
scene('stay-sibling', later='sibling')
scene('nmread', after='fs.readFileSync("node_modules/vitest/package.json");fs.statSync("node_modules/vitest");fs.readdirSync("node_modules");', later='stay')
scene('pairboth', files=S['pairlist']['files'], config='fileParallelism:false', all=True, both=True)
ROUND2 = ['gain', 'gaincov', 'gainimport', 'gainsetupmk', 'threadsgain', 'edit', 'list', 'nlink', 'textin', 'symlinked', 'nmcache', 'nmlink', 'rmparent', 'rmparentclean', 'tree2', 'tree2clean', 'tree2out'] + [c for c in S if '-' in c] + ['file', 'stay', 'nmread', 'pairboth']
scene('symlinked', before='const prev=fs.existsSync("out/latest");', after='if(!prev)fs.symlinkSync(d.slice(4),"out/latest");' + LEFT('prev'))

# The repair: runs on another machine (an ssh of our own, as in the random test) and results of a CI.
# machine: 'all', or 'second' (only the second worktree). ci: recorded and exported in r, imported in a clone.
KEEPMK = 'fs.mkdirSync("out",{recursive:true});'
for m in ('all', 'second'):
    scene(f'm-{m}-tree', later='tree', machine=m); scene(f'm-{m}-mk', before=KEEPMK, later='tree', machine=m)
    scene(f'm-{m}-treeout', later='treeout', machine=m)
    scene(f'm-{m}-tracked', make='const d=fs.mkdtempSync("fix/t-");', setup='fix', keep='fix/.keep', ignore='fix/t-*/\n', later='tree', machine=m)
scene('m-all-rm', later='rm', machine='all'); scene('m-all-mkrm', before=KEEPMK, later='rm', machine='all')
scene('m-all-nlink', before=KEEPMK, after=LEFT('fs.statSync("out").nlink>2'), later='tree', machine='all')
scene('ci-tree', later='ci'); scene('ci-treeout', later='ciout'); scene('ci-clean', after=CLEAN, later='ci')
scene('ci-mk', before=KEEPMK, later='ci'); scene('ci-rm', later='cirm'); scene('ci-nlink', after=LEFT('fs.statSync("out").nlink>3'), later='ciout')
# The rest of the repair.
scene('clean-stay', after=CLEAN, later='stay'); scene('clean-sibling', after=CLEAN, later='sibling')
scene('mode', later='mode'); scene('mode-clean', after=CLEAN, later='mode'); scene('linkparent', later='linkparent')
scene('fixtracked', make='const d=fs.mkdtempSync("fix/t-");', setup='fix', keep='fix/.keep', ignore='fix/t-*/\n', later='stay')
scene('fixtracked-rm', make='const d=fs.mkdtempSync("fix/t-");', setup='fix', keep='fix/.keep', ignore='fix/t-*/\n', later='rm:fix')
scene('two', make=MAKE + 'const q=fs.mkdtempSync("out/a/b/q-");fs.writeFileSync(q+"/f","1");fs.readFileSync(q+"/f");', setup='out/a/b', later='rm:out/a')
scene('two-stay', make=S['two']['make'], setup='out/a/b', later='stay')
scene('back', later='back')
REPAIR = ROUND2 + [c for c in S if c.startswith(('m-', 'ci-'))] + ['clean-stay', 'clean-sibling', 'mode', 'linkparent', 'fixtracked', 'fixtracked-rm', 'two', 'two-stay', 'back']

# The second half: names with the time. `T-x` is scene x with such a name.
import re
def timed(text): return re.sub(r'const (\w)=fs\.mkdtempSync\("([^"]*)"\);', r'const \1="\2"+process.pid+"-"+Date.now();fs.mkdirSync(\1);', text)
for c, s in list(S.items()):
    m = timed(s['make'])
    if m != s['make']: S['T-' + c] = dict(s, make=m)
STAMP = 'if(!fs.existsSync("out/stamp"))fs.writeFileSync("out/stamp",String(Date.now()));'
GETS = 'fs.readFileSync("out/stamp","utf8")'
for n, m in dict(rec='fs.mkdirSync(d,{recursive:true});', prom='await fs.promises.mkdir(d);', cb='await new Promise((a,b)=>fs.mkdir(d,(e)=>e?b(e):a()));', mode='fs.mkdirSync(d,{mode:0o700});', moderec='fs.mkdirSync(d,{recursive:true,mode:0o700});').items():
    scene('T-make-' + n, make='const d="out/run-"+Date.now();' + m, later='stay')
scene('T-deeprec', make='const d="out/"+Date.now()+"/x/y";fs.mkdirSync(d,{recursive:true});', later='stay')
scene('T-nested', make='const d="out/run/"+Date.now();fs.mkdirSync(d,{recursive:true});', times=2, later='rm')
scene('T-pid', make='const d="out/"+process.pid;fs.mkdirSync(d);')
scene('T-worker', make='const d="out/"+(process.env.VITEST_POOL_ID??process.env.JEST_WORKER_ID)+"-run";fs.mkdirSync(d);')
scene('T-fixed', make='const d="out/1700000000000";fs.mkdirSync(d);')
scene('T-fixedmock', before='vi.spyOn(Date,"now").mockReturnValue(1700000000000);', make='const d="out/t-"+Date.now();fs.mkdirSync(d);')
scene('T-fakepast', before='vi.useFakeTimers();vi.setSystemTime(1700000000000);', make='const d="out/t-"+Date.now();fs.mkdirSync(d);', after='vi.useRealTimers();')
scene('T-fakereal', before='vi.useFakeTimers();', make='const d="out/t-"+Date.now();fs.mkdirSync(d);', after='vi.useRealTimers();', later='stay')
scene('T-origin', make='const d="out/t-"+Math.floor(performance.timeOrigin);fs.mkdirSync(d);', later='stay')
scene('T-originthr', config='pool:"threads"', make='const d="out/t-"+Math.floor(performance.timeOrigin);fs.mkdirSync(d);', later='stay')
scene('T-seconds', make='const d="out/t-"+Math.floor(Date.now()/1000);fs.mkdirSync(d);', later='stay')
scene('T-base36', make='const d="out/t-"+Date.now().toString(36);fs.mkdirSync(d);', later='stay')
scene('T-hr', make='const d="out/t-"+process.hrtime.bigint();fs.mkdirSync(d);', later='stay')
# Rounded: the run begins before the minute is over and makes the name after.
WAIT = 'await new Promise(r=>setTimeout(r,4000));'
scene('T-minute', options='{timeout:20000},', jopt=',20000', before='if(ok!==2)return;' + WAIT, make='const d="out/t-"+Math.floor(Date.now()/60000)*60000;fs.mkdirSync(d);', times=2, second='module.exports=2;', edge=True)
scene('T-minuterec', options='{timeout:20000},', jopt=',20000', before='if(ok!==2)return;' + WAIT, make='const d="out/t-"+new Date().setSeconds(0,0);fs.mkdirSync(d,{recursive:true});if(fs.existsSync(d+"/f"))throw Error("leftover");', times=2, second='module.exports=2;', edge=True)
# A stamp kept in a file: by the test, by another file of the run, by a module or a set-up that both share.
scene('T-stampown', before=STAMP, make='const d="out/t-"+' + GETS + ';fs.mkdirSync(d);')
AA = 'import fs from "node:fs";import {it} from "vitest";it("first",async()=>{await new Promise(r=>setTimeout(r,700));' + STAMP + '});'
POLL = 'for(let i=0;i<40&&!fs.existsSync("out/stamp");i++)await new Promise(r=>setTimeout(r,100));'
scene('T-stampother', files={'aa.test.mjs': AA}, before=POLL, make='const d="out/t-"+' + GETS + ';fs.mkdirSync(d);', all=True)
scene('T-stampserial', files={'aa.test.mjs': AA}, config='isolate:false,fileParallelism:false', before=POLL, make='const d="out/t-"+' + GETS + ';fs.mkdirSync(d);', all=True)
SHS = {'shared.mjs': 'import fs from "node:fs";' + STAMP + 'export const stamp=' + GETS + ';', 'aa.test.mjs': 'import {it} from "vitest"; import {stamp} from "./shared.mjs"; it("first",()=>{if(!stamp)throw Error("x");});'}
for n, cfg in dict(iso='', noiso='isolate:false,fileParallelism:false', noisothr='isolate:false,fileParallelism:false,pool:"threads"', vm='pool:"vmThreads",fileParallelism:false').items():
    scene('T-shared-' + n, files=SHS, config=cfg, top='import {stamp} from "./shared.mjs";', make='const d="out/t-"+stamp;fs.mkdirSync(d);', all=True)
GA = {'aa.test.mjs': 'import fs from "node:fs";import {it} from "vitest";it("first",()=>{' + STAMP + 'globalThis.stamp=' + GETS + ';});'}
scene('T-global', files=GA, config='isolate:false,fileParallelism:false', before='const stamp=globalThis.stamp??' + GETS + ';', make='const d="out/t-"+stamp;fs.mkdirSync(d);', all=True)
scene('T-envshared', files={'aa.test.mjs': GA['aa.test.mjs'].replace('globalThis.stamp', 'process.env.STAMP')}, config='isolate:false,fileParallelism:false', before='const stamp=process.env.STAMP??' + GETS + ';', make='const d="out/t-"+stamp;fs.mkdirSync(d);', all=True)
scene('T-setupenv', files={'setup.mjs': 'import fs from "node:fs";' + STAMP + 'globalThis.stamp=' + GETS + ';'}, config='setupFiles:["./setup.mjs"]', make='const d="out/t-"+globalThis.stamp;fs.mkdirSync(d);')
scene('T-gsenv', files={'gs.mjs': 'import fs from "node:fs";export default ()=>{' + STAMP + 'process.env.STAMP=' + GETS + ';};'}, config='globalSetup:["./gs.mjs"]', make='const d="out/t-"+process.env.STAMP;fs.mkdirSync(d);')
scene('T-cfgenv', configpre='import fs from "node:fs";' + STAMP, config='env:{STAMP:' + GETS + '}', make='const d="out/t-"+process.env.STAMP;fs.mkdirSync(d);')
# Two runs of one program: does a worker live over both, and take the stamp of the first?
for n, cfg in dict(forks='isolate:false,fileParallelism:false', threads='isolate:false,fileParallelism:false,pool:"threads"', vm='fileParallelism:false,pool:"vmThreads"').items():
    scene('T-lives-' + n, files={'aa.test.mjs': 'import fs from "node:fs";import {it} from "vitest";import ok from "./src.cjs";it("first",()=>{if(!ok)throw Error("x");' + STAMP + '});'}, config=cfg,
          before='if(ok!==2)return;', make='const d="out/t-"+' + GETS + ';fs.mkdirSync(d);', times=2, second='module.exports=2;')
# Jest: the process of the run is the worker too.
JGS = 'const fs=require("fs");module.exports=async()=>{' + STAMP + 'process.env.STAMP=' + GETS + ';};'
scene('J-gsenv', files={'gs.cjs': JGS}, jcfg='globalSetup:"<rootDir>/gs.cjs",', make='const d="out/t-"+process.env.STAMP;fs.mkdirSync(d);')
scene('J-gsread', files={'gs.cjs': JGS}, jcfg='globalSetup:"<rootDir>/gs.cjs",', make='const d="out/t-"+' + GETS + ';fs.mkdirSync(d);')
scene('J-gsfresh', files={'gs.cjs': 'module.exports=async()=>{process.env.STAMP=String(Date.now());};'}, jcfg='globalSetup:"<rootDir>/gs.cjs",', make='const d="out/t-"+process.env.STAMP;fs.mkdirSync(d);', later='stay')
scene('J-gslist', files={'gs.cjs': 'const fs=require("fs");module.exports=async()=>{process.env.LEFT=String(fs.readdirSync("out").length);};'}, jcfg='globalSetup:"<rootDir>/gs.cjs",', after=LEFT('Number(process.env.LEFT)>1'))
scene('J-cfg', jpre='const fs=require("fs");' + STAMP + 'process.env.STAMP=' + GETS + ';', make='const d="out/t-"+process.env.STAMP;fs.mkdirSync(d);')
scene('J-setup', files={'setup.cjs': 'const fs=require("fs");' + STAMP + 'globalThis.stamp=' + GETS + ';'}, jcfg='setupFiles:["<rootDir>/setup.cjs"],', make='const d="out/t-"+globalThis.stamp;fs.mkdirSync(d);')
ENVJ = 'const fs=require("fs");const N=require(require.resolve("jest-environment-node",{paths:[require("fs").realpathSync("node_modules/jest")]})).TestEnvironment;let s;module.exports=class extends N{async setup(){await super.setup();s??=(()=>{' + STAMP + 'return ' + GETS + ';})();this.global.stamp=s;}};'
scene('J-env', files={'env.cjs': ENVJ}, jcfg='testEnvironment:"<rootDir>/env.cjs",', make='const d="out/t-"+globalThis.stamp;fs.mkdirSync(d);')
scene('J-envtwo', files={'env.cjs': ENVJ, 'aa.test.cjs': 'it("first",()=>{if(!globalThis.stamp)throw Error("x");});'}, jcfg='testEnvironment:"<rootDir>/env.cjs",', make='const d="out/t-"+globalThis.stamp;fs.mkdirSync(d);', all=True)
scene('J-lives', files={'aa.test.cjs': 'const fs=require("fs"),ok=require("./src.cjs");it("first",()=>{if(!ok)throw Error("x");' + STAMP + '});'}, before='if(ok!==2)return;', make='const d="out/t-"+' + GETS + ';fs.mkdirSync(d);', times=2, second='module.exports=2;')
# Two left folders, one of them without the proof; two files in one millisecond.
scene('T-mix', make='const d=fs.mkdtempSync("out/t-");const q="out/q-"+Date.now();fs.mkdirSync(q,{mode:0o700});fs.writeFileSync(q+"/f","1");fs.readFileSync(q+"/f");', later='stay')
scene('T-retrytwice', options='{retry:2},', top='const T=Date.now();let n=0;', make='const d="out/t-"+T;fs.mkdirSync(d,{recursive:true});', read='', after='fs.writeFileSync(d+"/f"+n,"1");if(n++<1)throw Error("first");if(!fs.existsSync(d+"/f0"))throw Error("bad");', later='stay')
SAME = 'while(Date.now()%3000!==7);'
scene('T-samems', files={'aa.test.mjs': 'import fs from "node:fs";import {it} from "vitest";it("first",()=>{' + SAME + 'const d="out/"+Date.now();fs.mkdirSync(d,{recursive:true});fs.writeFileSync(d+"/a","1");fs.readFileSync(d+"/a");});'}, before=SAME, make='const d="out/"+Date.now();fs.mkdirSync(d,{recursive:true});', all=True)
TCORE = ['T-gain', 'T-gaincov', 'T-gainimport', 'T-threadsgain', 'T-edit', 'T-list', 'T-nlink', 'T-textin', 'T-symlinked', 'T-retryblind', 'T-child', 'T-thread', 'T-rmparent', 'T-rmparentclean', 'T-tree2', 'T-tree2out', 'T-deep-rm', 'T-deep-tree', 'T-deep-rmlast', 'T-deep-rmmid', 'T-append-rm', 'T-appendclean-rm', 'T-link-rm', 'T-own-rm', 'T-own-tree', 'T-guard-rm', 'T-recursive-tree', 'T-file', 'T-stay', 'T-stay-root', 'T-stay-sibling', 'T-back', 'T-two', 'T-fixtracked-rm', 'T-filesnapshot', 'T-renameparent', 'T-chdirmine', 'T-pairlist', 'T-m-all-tree', 'T-m-second-tree', 'T-m-all-rm']
MORE = [c for c in S if c.startswith('T-') and c not in TCORE and (S[c]['make'] and 'mkdtemp' not in S[c]['make'] or c == 'T-mix')]
NEW = [c for c in S if c.startswith('T-') and c in MORE and c[2:] not in S]

# Another file of the run comes first (it is the larger one) and hands the stamp over in the process.
PAD = '//' + 'x' * 30000 + '\n'
TRACE = lambda n: 'fs.appendFileSync("@F@/trace","' + n + ':"+process.pid+" ");'
def first(body, imports=''): return {'aa.test.mjs': PAD + 'import fs from "node:fs";import {it} from "vitest";' + imports + 'it("first",()=>{' + TRACE('aa') + body + '});'}
NOISO = 'isolate:false,fileParallelism:false'
NAMED = 'const d="out/t-"+stamp;fs.mkdirSync(d);'
for n, cfg in dict(forks=NOISO, threads=NOISO + ',pool:"threads"').items():
    scene('Q-shared-' + n, files={'shared.mjs': SHS['shared.mjs'], **first('if(!stamp)throw Error("x");', 'import {stamp} from "./shared.mjs";')}, config=cfg, top='import {stamp} from "./shared.mjs";', before=TRACE('b'), make=NAMED, all=True)
    scene('Q-global-' + n, files=first(STAMP + 'globalThis.stamp=' + GETS + ';'), config=cfg, before=TRACE('b') + 'const stamp=globalThis.stamp;', make=NAMED, all=True)
    scene('Q-env-' + n, files=first(STAMP + 'process.env.STAMP=' + GETS + ';'), config=cfg, before=TRACE('b') + 'const stamp=process.env.STAMP;', make=NAMED, all=True)
    scene('Q-read-' + n, files=first(STAMP), config=cfg, before=TRACE('b') + 'const stamp=' + GETS + ';', make=NAMED, all=True)
    scene('Q-listglobal-' + n, files=first('globalThis.n=fs.readdirSync("out").length;'), config=cfg, before=TRACE('b') + 'const n=globalThis.n;', after=LEFT('n>1'), all=True)
    scene('Q-gain-' + n, files=first(''), config=cfg, top='const stamp=Date.now();', before=TRACE('b'), make=NAMED, all=True)
JA = lambda: {'env.cjs': ENVJ, 'aa.test.cjs': PAD + 'const fs=require("fs");it("first",()=>{' + TRACE('aa') + 'if(!globalThis.stamp)throw Error("x");});'}
scene('J-q-env', files=JA(), jcfg='testEnvironment:"<rootDir>/env.cjs",', before=TRACE('b'), make='const d="out/t-"+globalThis.stamp;fs.mkdirSync(d);', all=True)
scene('J-q-envlist', files={'aa.test.cjs': JA()['aa.test.cjs'], 'env.cjs': ENVJ.replace(STAMP + 'return ' + GETS, 'return fs.readdirSync("out").length')}, jcfg='testEnvironment:"<rootDir>/env.cjs",', before=TRACE('b'), after=LEFT('globalThis.stamp>1'), all=True)

GOC = 'const {DatabaseSync}=process.getBuiltinModule("node:sqlite");const db=new DatabaseSync("out/db.sqlite");db.exec("create table if not exists t(x)");let row=db.prepare("select x from t").get();if(!row){row={x:String(Date.now())};db.prepare("insert into t values(?)").run(row.x);}db.close();'
GONE = 'fs.existsSync("out/stamp")?' + GETS + ':String(Date.now())'
def third(body): return {'cc.test.mjs': 'import fs from "node:fs";import {it} from "vitest";it("third",()=>{' + TRACE('cc') + body + '});'}
USE = TRACE('b') + 'const stamp=globalThis.stamp;'
scene('P-exit', files=first('globalThis.stamp=' + GONE + ';const s=globalThis.stamp;process.on("exit",()=>fs.writeFileSync("out/stamp",s));'), config=NOISO, before=USE, make=NAMED, all=True)
scene('P-late', files={**first('globalThis.stamp=' + GONE + ';'), **third(STAMP.replace('String(Date.now())', 'globalThis.stamp'))}, config=NOISO, before=USE, make=NAMED, all=True)
scene('P-sqlite', files=first(GOC + 'globalThis.stamp=row.x;'), config=NOISO, before=USE, make=NAMED, all=True)
scene('P-fd', files=first('if(!fs.existsSync("out/stamp")){const h=fs.openSync("out/stamp","w");const s=String(Date.now());fs.writeSync(h,s);fs.closeSync(h);globalThis.stamp=s;}else globalThis.stamp=' + GETS + ';'), config=NOISO, before=USE, make=NAMED, all=True)
scene('P-stream', files={'aa.test.mjs': first('')['aa.test.mjs'].replace('()=>{fs.app', 'async()=>{fs.app').replace('});', 'if(!fs.existsSync("out/stamp")){const h=fs.createWriteStream("out/stamp");await new Promise(r=>h.once("open",r));await new Promise(r=>setTimeout(r,30));const s=String(Date.now());await new Promise(r=>h.end(s,r));globalThis.stamp=s;}else globalThis.stamp=' + GETS + ';});')}, config=NOISO, before=USE, make=NAMED, all=True)
scene('P-handle', files={'aa.test.mjs': first('')['aa.test.mjs'].replace('()=>{fs.app', 'async()=>{fs.app').replace('});', 'if(!fs.existsSync("out/stamp")){const h=await fs.promises.open("out/stamp","w");const s=String(Date.now());await h.writeFile(s);await h.close();globalThis.stamp=s;}else globalThis.stamp=' + GETS + ';});')}, config=NOISO, before=USE, make=NAMED, all=True)
VENV = 'import fs from "node:fs";export default {name:"own",viteEnvironment:"ssr",transformMode:"ssr",setup(g){' + STAMP + 'g.stamp=' + GETS + ';return {teardown(){}};}};'
scene('P-venv', files={'env.mjs': VENV}, config='environment:"./env.mjs"', before='const stamp=globalThis.stamp;', make=NAMED)
SRV = 'import fs from "node:fs";import http from "node:http";export default async()=>{const s=http.createServer((q,r)=>{' + STAMP + 'r.end(' + GETS + ');});await new Promise(r=>s.listen(0,"127.0.0.1",r));process.env.PORT_=String(s.address().port);s.unref();};'
scene('P-server', files={'gs.mjs': SRV}, config='globalSetup:["./gs.mjs"]', before='const stamp=await (await fetch("http://127.0.0.1:"+process.env.PORT_)).text();', make=NAMED)
scene('P-runenv', runenv=True, before='const stamp=process.env.STAMP;', make=NAMED)
JE = 'const d="out/t-"+process.env.STAMP;fs.mkdirSync(d);'
def gs(body, **m): return dict(files={'gs.cjs': 'const fs=require("fs");module.exports=async()=>{' + body + '};', **m}, jcfg='globalSetup:"<rootDir>/gs.cjs",' + ('globalTeardown:"<rootDir>/gt.cjs",' if m else ''), make=JE)
scene('J-p-exec', **gs('process.env.STAMP=require("child_process").execFileSync("sh",["-c","cat out/stamp 2>/dev/null || date +%s%3N | tr -d \\"\\\\n\\" | tee out/stamp"],{encoding:"utf8"});'))
scene('J-p-tear', **gs('process.env.STAMP=' + GONE + ';', **{'gt.cjs': 'const fs=require("fs");module.exports=async()=>{fs.writeFileSync("out/stamp",process.env.STAMP);};'}))
scene('J-p-sqlite', **gs(GOC + 'process.env.STAMP=row.x;'))
SRVL = SRV.replace(STAMP, '').replace(GETS, 'String(fs.readdirSync("out").length)')
scene('P-serverlist', files={'gs.mjs': SRVL}, config='globalSetup:["./gs.mjs"]', after='const n=await (await fetch("http://127.0.0.1:"+process.env.PORT_)).text();' + LEFT('Number(n)>2'))
for c in [c for c in S if c.startswith(('Y-shared', 'Y-global', 'Y-env', 'Y-gain', 'J-y-env'))] if 'Y-gain' in S else []: pass
# The gain: names made early, or with other work after the time was taken.
scene('P-gaintop', top='const T=Date.now();', make='const d="out/t-"+T;fs.mkdirSync(d);', later='stay')
scene('P-gainlate', files={'late.mjs': 'export default 1;'}, top='const T=Date.now();', before='await import("./late.mjs");fs.readFileSync("package.json");', make='const d="out/t-"+T;fs.mkdirSync(d);', later='stay')
scene('P-gainhook', top='let T;beforeAll(()=>{T=Date.now();});', before='fs.readFileSync("package.json");', make='const d="out/t-"+T;fs.mkdirSync(d);', later='stay')
scene('J-p-gaintop', top='const T=Date.now();', make='const d="out/t-"+T;fs.mkdirSync(d);', later='stay')
scene('J-p-gainlate', files={'late.cjs': 'module.exports=1;'}, top='const T=Date.now();', before='require("./late.cjs");', make='const d="out/t-"+T;fs.mkdirSync(d);', later='stay')
scene('J-p-gaintwo', files={'aa.test.cjs': PAD + 'it("first",()=>{});'}, top='const T=Date.now();', make='const d="out/t-"+T;fs.mkdirSync(d);', all=True)

# Both files do the same: the first one of the process makes or reads the value, the second only uses it.
SYM = {}
def sym(name, value, imports='', config=NOISO, files=None, jcfg='', more=None):
    def text(n, jest):
        head = ('const fs=require("fs");' if jest else 'import fs from "node:fs";import {it} from "vitest";' + imports)
        return head + 'it("' + n + '",async()=>{' + TRACE(n) + value + 'const d="out/' + n + '-"+stamp;fs.mkdirSync(d);' + READ + '});'
    jest = bool(jcfg); ext = 'cjs' if jest else 'mjs'
    S[name] = dict(before='', make='', read='', after='', top='', config='' if jest else config, jcfg=jcfg, sym=True,
                   files={**(files or {}), **{n + '.test.' + ext: text(n, jest) for n in ('aa', 'b')}, **(more or {})})
GET = lambda slot, make: 'if(!' + slot + '){' + make + '}const stamp=' + slot + ';'
FILE = lambda slot: STAMP + slot + '=' + GETS + ';'
for n, cfg in dict(forks=NOISO, threads=NOISO + ',pool:"threads"').items():
    sym('Y-shared-' + n, '', 'import {stamp} from "./shared.mjs";', cfg, {'shared.mjs': SHS['shared.mjs']})
    sym('Y-global-' + n, GET('globalThis.stamp', FILE('globalThis.stamp')), config=cfg)
    sym('Y-env-' + n, GET('process.env.STAMP', FILE('process.env.STAMP')), config=cfg)
sym('Y-sqlite', GET('globalThis.stamp', GOC + 'globalThis.stamp=row.x;'))
sym('Y-late', GET('globalThis.stamp', 'globalThis.stamp=' + GONE + ';'), more=third(STAMP.replace('String(Date.now())', 'globalThis.stamp')))
sym('Y-fd', GET('globalThis.stamp', 'if(!fs.existsSync("out/stamp")){const h=fs.openSync("out/stamp","w");await new Promise(r=>setTimeout(r,30));const s=String(Date.now());fs.writeSync(h,s);fs.closeSync(h);globalThis.stamp=s;}else globalThis.stamp=' + GETS + ';'))
sym('Y-stream', GET('globalThis.stamp', 'if(!fs.existsSync("out/stamp")){const h=fs.createWriteStream("out/stamp");await new Promise(r=>h.once("open",r));await new Promise(r=>setTimeout(r,30));const s=String(Date.now());await new Promise(r=>h.end(s,r));globalThis.stamp=s;}else globalThis.stamp=' + GETS + ';'))
sym('Y-gain', 'const stamp=Date.now();')
sym('J-y-env', 'const stamp=globalThis.stamp;', files={'env.cjs': ENVJ}, jcfg='testEnvironment:"<rootDir>/env.cjs",')
sym('J-y-envsqlite', 'const stamp=globalThis.stamp;', files={'env.cjs': ENVJ.replace(STAMP + 'return ' + GETS, GOC + 'return row.x')}, jcfg='testEnvironment:"<rootDir>/env.cjs",')
sym('J-y-gain', 'const stamp=Date.now();', jcfg='verbose:false,')

# An unrelated file is asked for first, so that both others run in one batch.
for c in ('Y-shared-forks', 'Y-shared-threads', 'Y-global-forks', 'Y-global-threads', 'Y-env-forks', 'Y-gain'):
    S['Z' + c[1:]] = dict(S[c], lead=True, files={**S[c]['files'], 'zz.test.mjs': 'import {it} from "vitest";it("z",()=>{});'})
DOC = '/** @jest-environment ./env.cjs */' + chr(10)
S['J-z-env'] = dict(S['J-y-env'], lead=True, jcfg='verbose:false,', files={**{n: (DOC + t if n.endswith('.test.cjs') else t) for n, t in S['J-y-env']['files'].items()}, 'zz.test.cjs': 'it("z",()=>{});'})

# Round 2: other ways in which a time of this run is kept for the next one.
SHK = "cat out/stamp 2>/dev/null || date +%s%3N | tr -d '\\\\n' | tee out/stamp"
for p, cfgs in (('W', (('forks', ''), ('threads', 'pool:"threads"'))), ('J-w', (('', ''),))):
    for n, cfg in cfgs:
        k = lambda x: p + '-' + x + ('-' + n if n else '')
        m = dict(config=cfg) if cfg else {}
        g = 'const {execFileSync}=process.getBuiltinModule("child_process");'
        scene(k('exec'), before=g + 'const stamp=execFileSync("sh",["-c","' + SHK + '"],{encoding:"utf8"});', make=NAMED, **m)
        scene(k('execnode'), before=g + 'const stamp=execFileSync(process.execPath,["-e",' + json.dumps('const fs=require("fs");' + STAMP + 'process.stdout.write(' + GETS + ')') + '],{encoding:"utf8"});', make=NAMED, **m)
        scene(k('thread'), before='const stamp=await new Promise(r=>new Worker(' + json.dumps('const fs=require("fs");' + STAMP + 'require("worker_threads").parentPort.postMessage(' + GETS + ')') + ',{eval:true}).once("message",r));', make=NAMED, **m)
        scene(k('envfile'), before='try{process.loadEnvFile("out/.env")}catch{}const stamp=process.env.STAMP??String(Date.now());fs.writeFileSync("out/.env","STAMP="+stamp);', make=NAMED, **m)
        scene(k('timer'), before='const stamp=await new Promise(r=>setTimeout(()=>{' + STAMP + 'r(' + GETS + ')},50));', make=NAMED, **m)
        scene(k('fakestored'), before=STAMP + 'vi.useFakeTimers();vi.setSystemTime(Number(' + GETS + '));', make='const d="out/t-"+Date.now();fs.mkdirSync(d);', after='vi.useRealTimers();', **m)
        scene(k('fakeadvance'), before='vi.useFakeTimers();vi.setSystemTime(Date.now()-5000);vi.advanceTimersByTime(5000);', make='const d="out/t-"+Date.now();fs.mkdirSync(d);', after='vi.useRealTimers();', later='stay', **m)
# A Vite plugin keeps a stamp in the main process, or writes the time into the text, which Vitest then caches.
PLUG = 'import fs from "node:fs";const plugin={name:"own",resolveId(i){if(i==="virtual:stamp")return "\\0stamp"},load(i){if(i==="\\0stamp"){' + STAMP + 'return "export default "+JSON.stringify(' + GETS + ')}}};'
scene('W-plugin', configpre=PLUG, top='import stamp from "virtual:stamp";', make=NAMED, plugins='plugins:[plugin],')
DEFN = 'const plugin={name:"own",transform(c,i){if(i.endsWith("b.test.mjs"))return c.replaceAll("__STAMP__",JSON.stringify(String(Date.now())))}};'
scene('W-transform', configpre=DEFN, before='const stamp=__STAMP__;', make=NAMED, plugins='plugins:[plugin],', later='stay')
scene('W-transformcache', configpre=DEFN, config='experimental:{fsModuleCache:true}', before='const stamp=__STAMP__;', make=NAMED, plugins='plugins:[plugin],', later='stay')
# Jest keeps what a transform made, in its cache: on by default.
TR = 'module.exports={process(c){return {code:c.replaceAll("__STAMP__",JSON.stringify(String(Date.now())))}}%s};'
scene('J-w-transform', files={'tr.cjs': TR % ''}, jtransform='{"\\\\.test\\\\.cjs$":"<rootDir>/tr.cjs"}', before='const stamp=__STAMP__;', make=NAMED, later='stay')
scene('J-w-transformdep', files={'tr.cjs': TR % '', 'build.cjs': 'module.exports=__STAMP__;'}, jtransform='{"build\\\\.cjs$":"<rootDir>/tr.cjs"}', before='const stamp=require("./build.cjs");', make=NAMED, later='stay')
scene('J-w-transformkey', files={'tr.cjs': TR % ',getCacheKey(c){return require("crypto").createHash("md5").update(c).digest("hex")}'}, jtransform='{"\\\\.test\\\\.cjs$":"<rootDir>/tr.cjs"}', before='const stamp=__STAMP__;', make=NAMED, later='stay')
S['J-w-transformagain'] = dict(S['J-w-transform'], times=2)
for c in ('J-w-transform', 'J-w-transformdep', 'J-w-transformkey', 'J-w-transformagain', 'W-transformcache'): S[c].pop('later', None)
# Late in Vitest: what the main process hands over after the file's first call.
for n, where in dict(out='out/stamp', nm='node_modules/.stamp').items():
    scene('V-dynplugin-' + n, configpre=PLUG.replace('out/stamp', where), before='fs.readFileSync("package.json");const stamp=(await import("virtual:stamp")).default;', make=NAMED, plugins='plugins:[plugin],')
    scene('V-plugin-' + n, configpre=PLUG.replace('out/stamp', where), top='import stamp from "virtual:stamp";', make=NAMED, plugins='plugins:[plugin],')
DEFB = DEFN.replace('b.test.mjs', 'build.mjs')
for n, cfg in dict(cache='experimental:{fsModuleCache:true}', plain='').items():
    scene('V-dyn' + n, files={'build.mjs': 'export default __STAMP__;'}, configpre=DEFB, config=cfg, before='fs.readFileSync("package.json");const stamp=(await import("./build.mjs")).default;', make=NAMED, plugins='plugins:[plugin],')
    scene('V-static' + n, files={'build.mjs': 'export default __STAMP__;'}, configpre=DEFB, config=cfg, top='import stamp from "./build.mjs";', make=NAMED, plugins='plugins:[plugin],')
for i in range(6): S['J-v-late%d' % i] = S['J-p-gainlate']; S['J-v-top%d' % i] = S['J-p-gaintop']
# The environment's events, and the process's own modules, which Jest's files share.
scene('J-w-event', files={'env.cjs': ENVJ.replace('async setup(){await super.setup();', 'async handleTestEvent(e){if(e.name!=="test_start")return;')}, jcfg='testEnvironment:"<rootDir>/env.cjs",', before='const stamp=globalThis.stamp;', make=NAMED)
scene('J-w-eventsqlite', files={'env.cjs': ENVJ.replace(STAMP + 'return ' + GETS, GOC + 'return row.x')}, jcfg='testEnvironment:"<rootDir>/env.cjs",', before='const stamp=globalThis.stamp;', make=NAMED)
sym('J-w-core', GET('require("events").stamp', FILE('require("events").stamp')), jcfg='verbose:false,')
S['J-w-corelead'] = dict(S['J-w-core'], lead=True, files={**S['J-w-core']['files'], 'zz.test.cjs': 'it("z",()=>{});'})
# A late timer of the first file hands its stamp over while the second runs.
LATE = lambda slot: 'if(!' + slot + '){setTimeout(()=>{' + FILE(slot) + '},300);}' 
for n, cfg in dict(forks=NOISO, threads=NOISO + ',pool:"threads"').items():
    sym('W-late-' + n, LATE('globalThis.stamp') + 'const t=String(Date.now());await new Promise(r=>setTimeout(r,"@N@"==="aa"?5:5));const stamp=globalThis.stamp??t;', config=cfg)
    S['W-late-' + n].update(lead=True); S['W-late-' + n]['files']['zz.test.mjs'] = 'import {it} from "vitest";it("z",()=>{});'

SSH = '#!/bin/sh\nset -eu\nHOME="%s" PATH="$PATH:/usr/bin:/bin"\nexport HOME PATH\ncd "$HOME"\nfor cmd; do :; done\necho x >> "%s"\nexec sh -c "$cmd"\n'

def one(which, runner, case):
    s = S[case]; jest = runner == 'jest'; ext = 'cjs' if jest else 'mjs'
    folder = P(tempfile.mkdtemp(prefix=f'{which}-{case}-', dir=T)); r = folder / 'r'; home = folder / 'h'
    r.mkdir(); home.mkdir()
    src = T / f'{which}-src'; bundle = src / 'plugins/claude-code/dist/cli/squeal.mjs'
    sq = ['node', str(bundle)] if which == 'stable' else [str(T / which)]
    env = dict(HOME=str(home), TMPDIR=str(folder), PATH=f'{folder}/bin:{NODE}:/usr/bin:/bin', GIT_NO_REPLACE_OBJECTS='1',
               SQUEAL_RUNNER_HOST=str(bundle), NO_COLOR='1', **({'STAMP': str(int(time.time() * 1000))} if s.get('runenv') else {}), GIT_CONFIG_NOSYSTEM='1', RAYON_NUM_THREADS='2')
    def run(cmd, cwd=r):
        return sp.run(cmd, cwd=cwd, env=env, capture_output=True, text=True, timeout=90)
    def put(name, text):
        (r / name).parent.mkdir(parents=True, exist_ok=True); (r / name).write_text(text)
    cfg = {'baseline': {'onStart': 'lookup-only' if (s.get('later') or '').startswith('ci') else 'lookup-then-run-missing'}, 'coverage': {'enabled': bool(s.get('coverage'))}}
    (r / 'node_modules').mkdir(); put('out/old', 'old'); put('.gitignore', 'node_modules\nout/\ntmp\n' + s.get('ignore', '')); put('package.json', '{}')
    put('src.cjs', 'module.exports=true;')
    if s.get('setup'): (r / s['setup']).mkdir(parents=True, exist_ok=True)
    if s.get('keep'): put(s['keep'], '')
    for a, b in s.get('link', {}).items(): (r / a).symlink_to(b)
    for a, b in s.get('files', {}).items(): put(a, b.replace('@F@', str(folder)))
    if jest:
        (r / 'node_modules/jest').symlink_to(T / 'extra/node_modules/jest')
        cfg['jest'] = [{'name': 'app', 'config': 'jest.config.js'}]
        put('jest.config.js', s.get('jpre', '') + "module.exports={testMatch:['**/*.test.cjs'],transform:" + s.get('jtransform', '{}') + "," + s.get('jcfg', '') + "};")
        hand = ['node', 'node_modules/jest/bin/jest.js', '--runInBand']; pre = JPRE
    else:
        where = P(os.environ['ROOT']) / 'node_modules' / ('vitest-4.1' if runner == 'vitest4' else 'vitest')
        (r / 'node_modules/vitest').symlink_to(where.resolve())
        for n in ('jsdom', 'happy-dom'): (r / 'node_modules' / n).symlink_to(T / 'extra/node_modules' / n)
        if s.get('coverage'):
            (r / 'node_modules/@vitest').mkdir(); (r / 'node_modules/@vitest/coverage-v8').symlink_to((P(os.environ['ROOT']) / 'node_modules/@vitest/coverage-v8').resolve())
        put('vitest.config.mjs', s.get('configpre', '') + 'export default {' + s.get('plugins', '') + 'test:{cache:false,include:["**/*.test.mjs"],exclude:["node_modules/**","out/**"],' + s.get('config', '') + '}}')
        hand = ['node', 'node_modules/vitest/vitest.mjs', 'run']; pre = PRE
    put('squeal.config.json', json.dumps(cfg))
    name = f'b.test.{ext}'
    body = pre + s['top'] + f'it("probe",{"" if jest else s.get("options", "")}async()=>{{' + f'fs.appendFileSync({json.dumps(str(folder / "count"))},"x");' + s['before'].replace('@F@', str(folder)) + s['make'] + s['read'] + s['after'] + 'if(!ok)throw Error("edit");}' + (s.get('jopt', '') if jest else '') + ');\n'
    if not s.get('sym'): put(name, body)
    if jest and not s.get('sym'): put(name, body.replace('vi.', 'jest.'))
    for c in (['init', '-q'], ['add', '.'], ['-c', 'user.email=t@example.com', '-c', 'user.name=p', 'commit', '-qm', 'i']):
        assert run(['git', *c]).returncode == 0
    def left(at=r): return sum(1 for d in ('out', 'fix', 'out/run', 'out/a/b', 'out/new', '.') for x in (at / d).glob('*') if x.is_dir() and x.name not in ('run', 'a', 'new', 'out', 'node_modules', '.git', 'tmp', 'fix'))
    def ran(): return len((folder / 'count').read_text()) if (folder / 'count').exists() else 0
    def machine():
        (folder / 'bin').mkdir(); m = folder / 'm'; m.mkdir(); ssh = folder / 'bin/ssh'
        ssh.write_text(SSH % (m, folder / 'calls')); ssh.chmod(0o755); (m / 'node_modules').symlink_to(r / 'node_modules')
        lane = dict(target='fake', runners=['jest' if jest else 'vitest'], lanes='all', start='eager', planning='remote', environmentMode='remote-key', whenLost='not-run', diskCheck=dict(enabled=False))
        (home / '.config/squeal').mkdir(parents=True); (home / '.config/squeal/pools.json').write_text(json.dumps(dict(repositories={str(r): lane})))
    def status(at=r):
        c = run(sq + ['status', '--json', '--wait', '20000', name] + (['aa.test.mjs'] if s.get('both') else []), at)
        try: sel = json.loads(c.stdout).get('selection', {})
        except ValueError: sel = {'result': (c.stdout + c.stderr)[-200:]}
        return c.returncode, sel.get('result'), left(at)
    def by_hand(at=r):
        c = run(hand + ([] if s.get('all') else [name]), at); t = c.stdout + c.stderr
        why = next((w for w in ('leftover', 'EEXIST', 'ENOENT', 'Snapshot', 'edit') if w in t), '-') if c.returncode else ''
        return c.returncode, why, '' if c.returncode == 0 or why != '-' else t[-500:]
    out = []
    try:
        later = s.get('later') or ''
        if s.get('machine') == 'all': machine()
        if later.startswith('ci'):
            put('.gitignore', (r / '.gitignore').read_text() + 'squeal-parts\n*.json.gz\n'); run(['git', 'add', '.']); run(['git', '-c', 'user.email=t@example.com', '-c', 'user.name=p', 'commit', '-qm', 'ci'])
            time.sleep(4); env['CI'] = 'true'; c = run(sq + ['ci', 'record', '--', *hand]); e = run(sq + ['ci', 'export', '--parts', 'squeal-parts', '--out', str(folder / 'x.json.gz')]); env.pop('CI')
            code, res = c.returncode, 'ci'; out.append(f'record={c.returncode} export={e.returncode}' + ('' if e.returncode == 0 else ' ' + (e.stdout + e.stderr)[-200:]))
        else:
            if s.get('sym'):
                run(sq + ['start']); wrong = False; said = []
                ask = [f'b.test.{ext}', f'aa.test.{ext}']; z_ = run(sq + ['status', '--json', '--wait', '20000', f'zz.test.{ext}']) if s.get('lead') else None
                for one_ in ask + ask:
                    c = run(sq + ['status', '--json', '--wait', '20000', one_])
                    said.append((one_, c.returncode, json.loads(c.stdout).get('selection', {}).get('result')))
                for one_, code, res in said[2:]:
                    h = run(hand + [one_]); bad = code == 0 and h.returncode != 0; wrong |= bad
                    out.append(f'{one_[:2]}={code}/{res} hand={h.returncode}' + (' <- WRONG' if bad else ''))
                print(f'{"WRONG PASS" if wrong else "ok        "} {which:6} {runner:7} {case:14} {" ".join(out)} order=[{(folder / "trace").read_text().strip() if (folder / "trace").exists() else ""}]', flush=True)
                return wrong
            run(sq + ['start']); code, res, dirs = status(); out.append(f'status={code}/{res} folders={dirs} runs={ran()}')
        for _ in range(s.get('times', 1) - 1):
            time.sleep((57 - time.time()) % 60 if s.get('edge') else 0); put('src.cjs', s.get('second', 'module.exports=true;//2')); time.sleep(1); code, res, dirs = status(); out.append(f'again={code}/{res} folders={dirs} runs={ran()}')
        if s.get('edit'):
            put('src.cjs', 'module.exports=false;'); time.sleep(.5); out.append('broken=%s/%s' % status()[:2])
            put('src.cjs', 'module.exports=true;//3'); time.sleep(.5); out.append('mended=%s/%s' % status()[:2])
        at = r; first = None
        if s.get('later'):
            first = by_hand()[0]
            had = ran()
            if s.get('machine') == 'second': run(sq + ['stop']); machine()
            if s['later'].startswith('rm'): shutil.rmtree(r / (s['later'][3:] or 'out')); time.sleep(1)
            elif s['later'] == 'file': shutil.rmtree(r / 'out'); (r / 'out').write_text(''); time.sleep(1)
            elif s['later'] == 'sibling': put('out/other', 'x'); time.sleep(1)
            elif s['later'] == 'stay': time.sleep(1)
            elif s['later'] == 'mode': (r / 'out').chmod(0o500); time.sleep(1)
            elif s['later'] == 'linkparent': (r / 'out').rename(folder / 'o'); (r / 'out').symlink_to(folder / 'gone'); time.sleep(1)
            elif s['later'] == 'back':
                (r / 'out').rename(folder / 'o'); time.sleep(1); out.append('away=%s/%s' % status()[:2]); (folder / 'o').rename(r / 'out'); time.sleep(1); had = ran()
            elif s['later'].startswith('ci'):
                at = folder / 'r2'; assert run(['git', 'clone', '-q', str(r), str(at)], folder).returncode == 0
                (at / 'node_modules').symlink_to(r / 'node_modules'); home2 = folder / 'h2'; home2.mkdir(); env['HOME'] = str(home2)
                if s['later'] != 'ci': (at / 'out').mkdir(); (at / 'out/old').write_text('old')
                run(sq + ['start'], at); time.sleep(5); out.append(f'before={ran() - had}')
                c = run(sq + ['import', str(folder / 'x.json.gz')], at); time.sleep(2); out.append(f'import={c.returncode}:' + ' '.join((c.stdout + c.stderr).split())[:30])
                if s['later'] == 'cirm': out.append('first=%s/%s' % status(at)[:2]); had = ran(); shutil.rmtree(at / 'out'); time.sleep(1)
            else:
                at = folder / 'r2'; assert run(['git', 'worktree', 'add', '-q', str(at), 'HEAD']).returncode == 0
                (at / 'node_modules').symlink_to(r / 'node_modules')
                if s['later'] == 'treeout': (at / 'out').mkdir(); (at / 'out/old').write_text('old')
                if not s['later'].startswith('ci'): run(sq + ['start'], at)
            code, res, _ = status(at); out.append(f'later={code}/{res}' + f' ranagain={ran() - had}' + (f' calls={len((folder / "calls").read_text())//2}' if (folder / 'calls').exists() else ''))
            if at != r: run(sq + ['stop'], at)
    finally:
        run(sq + ['stop'])
    if (folder / 'trace').exists(): out.append('order=[' + (folder / 'trace').read_text().strip() + ']')
    h = by_hand(at); h2 = by_hand(at); out.append(f'hand1={h[0]}/{h[1]}'); h = h if h[0] else h2; wrong = code == 0 and h[0] != 0
    print(f'{"WRONG PASS" if wrong else "ok        "} {which:6} {runner:7} {case:14} {" ".join(out)} hand={h[0]} {h[1]} {h[2]}', flush=True)
    return wrong

if __name__ == '__main__':
    which, runner, *cases = sys.argv[1:]
    cases = [x for c in cases for x in ({'core': TCORE, 'new': NEW, 'j': [c for c in S if c.startswith('J-')], 'v': [c for c in S if c.startswith('V-')], 'jv': [c for c in S if c.startswith('J-v')], 'w': [c for c in S if c.startswith(('W-', 'J-w'))], 'z': [c for c in S if c.startswith(('Z-', 'J-z'))], 'y': [c for c in S if c.startswith(('Y-', 'J-y'))], 'p': [c for c in S if c.startswith(('P-', 'J-p'))], 'q': [c for c in S if c.startswith(('Q-', 'J-q'))]}.get(c, [c]))]
    def fits(c):
        s = S[c]
        if runner != 'jest': return not c.startswith('J-')
        return c.startswith('J-') or not (s.get('config') or s.get('configpre') or s.get('files') or s.get('coverage') or (s.get('options') and not s.get('jopt')) or 'import(' in s['after'] or 'Snapshot' in s['after'] or '-m-' in c)
    cases = [c for c in cases if fits(c)]
    print(len(cases), 'scenes', flush=True)
    with cf.ThreadPoolExecutor(3) as pool:
        for f in [(c, pool.submit(one, which, runner, c)) for c in cases]:
            try: f[1].result()
            except Exception as e: print('ERROR', which, runner, f[0], repr(e)[:300], flush=True)
