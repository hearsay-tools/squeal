const fs=require('node:fs'),path=require('node:path'),{spawnSync}=require('node:child_process');
const temp=process.env.TMPDIR, home=fs.mkdtempSync(temp+'/cases-'),out=home+'/records',root=home+'/tree',file=root+'/program.cjs';
fs.mkdirSync(out);const recorder='/src/runners/observe/recorder.cjs';
const mode=process.argv[2]; console.log('RUN', mode,process.version);
const pre=`Error.stackTraceLimit=60;
const fs=require('fs'),p=fs.promises,{pathToFileURL}=require('url'),path=require('path');
const log=(...x)=>console.log(JSON.stringify(x));
function err(e){log('err',e.name,e.code,e.message,...e.stack.split('\\n').filter(l=>l.includes('program.cjs')))}
const norm=x=>String(x).replace(/temp-\\w{6}/g,'TEMP');
async function step(name,how,...args){try{
let x=how===0 ? fs[name+'Sync'](...args) : how===1 ? await new Promise((ok,no)=>fs[name](...args,(e,x)=>e?no(e):ok(x))) : await p[name](...args);
log(name,name==='stat'?x.isDirectory():Array.isArray(x)?x.map(norm).sort():norm(x))
}catch(e){err(e)}}
(async()=>{
`;
const targeted=[
`const mode={valueOf(){log('coerced');return 7}};await p.mkdir('x',{recursive:true,mode}).catch(err)`,
`const o=Object.create(new Proxy({},{has(t,k){log('has',k);return false}}));await p.mkdir('x',o);`,
`const o=Object.create(new Proxy({},{has(t,k){o.recursive=true;return false}}));await p.mkdir('gone/x',o).then(()=>log('success'),err)`,
`const b=Buffer.from('x');b.toString=()=>{log('called');return 'x'};await p.mkdir(b);`,
`const o={recursive:true,get mode(){log('getter');return 448}};await p.mkdir('a',o);`,
`const o=new Proxy({recursive:true},{get(t,k){log(k);return t[k]}});await p.mkdir('a',o)`,
`for(const opts of [{mode:0xffffffff},{recursive:1},'x',null]){const a=p.mkdir('x',opts).catch(err);queueMicrotask(()=>log('tick'));await a}`,
`await Promise.race([p.mkdir('old').catch(err),Promise.resolve(2)]).then(log);`,
`await Promise.all([p.mkdir('old'),p.mkdir('fresh')]).catch(err)`,
`await p.mkdir('old')`,
`fs.chmodSync('old',0o500);await p.mkdir('old/no').catch(err);fs.chmodSync('old',0o700)`,
`const d=p.mkdir('x');await new Promise(r=>setTimeout(r,60));log(await Promise.race([d,Promise.resolve(1)]))`,
`await p.mkdir('old/a/b',{recursive:true});fs.symlinkSync('old/a','link');await p.mkdir('link/x');await p.mkdir(pathToFileURL('url'));await p.mkdir(Buffer.from('buf'));process.chdir('old');await p.mkdir('cwd')`,
`const x=p.mkdir('bad\\0');x.catch(err);queueMicrotask(()=>log('tick'))`,
`p.mkdir('old')`,
`await p.mkdir('old',{recursive:true});fs.renameSync('old','moved');await p.mkdir('old')`,
];
let s=1329;const int=n=>((s=(Math.imul(s,1664525)+1013904223)>>>0)>>>8)%n;
function program(i){let code=''; for(let j=0;j<14;j++){
const name=['mkdir','mkdir','mkdtemp','writeFile','rm','rename','stat','readdir'][int(8)];
const p=()=>['old','old/child','x','y','x/f','gone/f','old/file','none'][int(8)];
const a=JSON.stringify(name==='mkdtemp'?'temp-':p()); const param=[a,`Buffer.from(${a})`,`pathToFileURL(${a})`][int(3)];
const opt=name==='mkdir'?['',',{recursive:true}',',{recursive:false}',',{mode:448}',',{mode:"0700"}',',{recursive:1}',',null'][int(7)]:name==='rm'?',{recursive:true,force:true}':name==='rename'?','+JSON.stringify(p()):name==='writeFile'?`, 'value'`:'';
code+=`await step('${name}',${int(3)},${param}${opt});\n`}
return code+['',`p.mkdir('missing/no')`,`p.mkdir('z',{recursive:1})`,`await Promise.all([p.mkdir('new',{recursive:true}),p.mkdir('new',{recursive:true})]);`,`await Promise.race([p.mkdir('q'),Promise.resolve('tick')]).then(log)`,`p.mkdir('ok')`][i%6]}
function run(source,version,idx){fs.mkdirSync(root);fs.mkdirSync(root+'/old');fs.writeFileSync(root+'/old/file','ok');fs.writeFileSync(file,pre+source+'\n})()\n');
const env={...process.env,SQUEAL_OBSERVE:JSON.stringify({out,root,file})};const r=spawnSync(process.execPath,[...(version?['--require',(version==='head'?process.cwd():temp+'/base')+recorder]:[]),file],{cwd:root,env,encoding:'utf8',timeout:5000});
if(r.error)throw r.error;
if(idx===12&&version&&mode==='targeted'){for(const name of fs.readdirSync(out)){const entries=fs.readFileSync(out+'/'+name,'utf8').trim().split('\n').map(JSON.parse);if(entries.some(e=>e.w?.includes(root+'/url'))) console.log('paths',version,entries.flatMap(e=>e.b||[]))}}
fs.rmSync(root,{recursive:true});return JSON.stringify([r.status,r.signal,r.stdout,r.stderr.split('\n').filter(l=>!l.startsWith('    at ')||l.includes('program.cjs'))])}
let total=0,errs=0,miss=0,exits={};for(let i=0;i<(mode==='random'?2000:targeted.length);i++){
const source=mode==='random'?program(i):targeted[i];const a=run(source,null,i),c=run(source,'head',i);total++;const [exit,,stdout]=JSON.parse(a);exits[exit]=(exits[exit]||0)+1;errs+=(stdout.match(/"err"/g)||[]).length;
if(mode==='targeted'||a!==c){const b=run(source,'base',i);if(a!==c)miss++;if(miss<8) console.log('CASE',i,'baseEqual',a===b,'headEqual',a===c,a===c?'':JSON.stringify({source,a,b,c}))}
if(total%500===0)console.log('progress',total)}console.log('RESULT',process.version,{total,errs,miss,exits},'files',fs.readdirSync(out).length)
