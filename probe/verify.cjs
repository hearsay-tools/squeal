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
`await Promise.race([p.mkdir('bad\\0/../x'),Promise.resolve('win')]).then(log,err)`,
`await Promise.race([p.mkdir(Buffer.from('bad\\0/../x')),Promise.resolve('win')]).then(log,err)`,
`const x=p.mkdir('bad\\0/../x');x.catch(err);queueMicrotask(()=>log('tick'));`,
`fs.mkdirSync('tree/in',{recursive:true});fs.symlinkSync('tree/in','link');fs.mkdirSync('link/../old');log(fs.readdirSync('old'));`,
`fs.mkdirSync('tree/in',{recursive:true});fs.symlinkSync('tree/in','link');await require('util').promisify(fs.mkdir)('link/../old');log(fs.readdirSync('old'));`,
`fs.mkdirSync('tree/in',{recursive:true});fs.symlinkSync('tree/in','link');await p.mkdir('link/../old');log(fs.readdirSync('old'));`,
`const b=Buffer.from('x');b.toString=()=>{log('called');return 'x'};await p.mkdir(b);`,
`await p.mkdir(Buffer.from([0xff]));log(fs.readdirSync('\uFFFD'));`,
`fs.mkdirSync('tree/in',{recursive:true});fs.symlinkSync('tree/in','link');await p.mkdir(Buffer.from('link/../old'));log(fs.readdirSync('old'));`,
`fs.mkdirSync('tree/in',{recursive:true});fs.symlinkSync('tree/in','link');await p.mkdir('link/../old',{recursive:true});log(fs.readdirSync('old'));`,
`fs.symlinkSync('old','alias');await p.mkdir('alias/created',{recursive:true});log(fs.readdirSync('old'));`,
`await p.mkdir('old/sub',{recursive:true});await p.rename('old','moved');await p.mkdir('old',{recursive:true});log(fs.readdirSync('old'));`,
`await p.mkdir('old',{recursive:true});await p.rm('old',{recursive:true});await p.mkdir('old');log(fs.readdirSync('old'));`,
`await Promise.all([p.mkdir('old/child',{recursive:true}),p.mkdir('old/child',{recursive:true})]);log(fs.readdirSync('old'));`,
`await p.mkdir('old',{recursive:true});await Promise.allSettled([p.mkdir('old'),p.mkdir('old',{recursive:true})]);log(fs.readdirSync('old'));`,
];
let s=1329;const int=n=>((s=(Math.imul(s,1664525)+1013904223)>>>0)>>>8)%n;
function program(i){let code=''; for(let j=0;j<14;j++){
const name=['mkdir','mkdir','mkdtemp','writeFile','rm','rename','stat','readdir'][int(8)];
const p=()=>['old','old/child','x','y','x/f','gone/f','old/file','none'][int(8)];
const a=JSON.stringify(name==='mkdtemp'?'temp-':p()); const param=[a,`Buffer.from(${a})`,`pathToFileURL(${a})`][int(3)];
const opt=name==='mkdir'?['',',{recursive:true}',',{recursive:false}',',{mode:448}',',{mode:"0700"}',',{recursive:1}',',null'][int(7)]:name==='rm'?',{recursive:true,force:true}':name==='rename'?','+JSON.stringify(p()):name==='writeFile'?`, 'value'`:'';
code+=`await step('${name}',${int(3)},${param}${opt});\n`}
return code+['',`p.mkdir('missing/no')`,`p.mkdir('z',{recursive:1})`,`await Promise.all([p.mkdir('new',{recursive:true}),p.mkdir('new',{recursive:true})]);`,`await Promise.race([p.mkdir('q'),Promise.resolve('tick')]).then(log)`,`p.mkdir('ok')`][i%6]}
function run(source,version,idx){fs.mkdirSync(root);fs.mkdirSync(root+'/old');fs.mkdirSync(root+'/\uFFFD');fs.writeFileSync(root+'/\uFFFD/file','old');fs.writeFileSync(root+'/old/file','ok');fs.writeFileSync(file,pre+source+'\n})()\n');
const env={...process.env,SQUEAL_OBSERVE:JSON.stringify({out,root,file})};const r=spawnSync(process.execPath,[...(version?['--require',version==='fix'?process.cwd()+recorder:temp+'/'+version+'-pkg/dist/observe/recorder.cjs']:[]),file],{cwd:root,env,encoding:'utf8',timeout:5000});
if(r.error)throw r.error;
if(version){for(const name of fs.readdirSync(out)){const entries=fs.readFileSync(out+'/'+name,'utf8').trim().split('\n').map(JSON.parse);console.log('made',idx,version,entries.flatMap(e=>e.b||[]).map(x=>x.split(root+'/').at(-1)));fs.unlinkSync(out+'/'+name)}}
fs.rmSync(root,{recursive:true});return JSON.stringify([r.status,r.signal,r.stdout,r.stderr.split('\n').filter(l=>!l.startsWith('    at ')||l.includes('program.cjs'))])}
let total=0,errs=0,miss=0,exits={};for(let i=0;i<(mode==='random'?2000:targeted.length);i++){
const source=mode==='random'?program(i):targeted[i];const a=run(source,null,i),c=run(source,'fix',i);total++;const [exit,,stdout]=JSON.parse(a);exits[exit]=(exits[exit]||0)+1;errs+=(stdout.match(/"err"/g)||[]).length;
if(mode==='targeted'||a!==c){const b=run(source,'beta',i);if(i>=6 && i<=8)run(source,'head',i);if(a!==c)miss++;if(miss<8) console.log('CASE',i,'betaEqual',a===b,'fixEqual',a===c,a===c?'':JSON.stringify({source,a,b,c}))}
if(total%500===0)console.log('progress',total)}console.log('RESULT',process.version,{total,errs,miss,exits},'files',fs.readdirSync(out).length)
