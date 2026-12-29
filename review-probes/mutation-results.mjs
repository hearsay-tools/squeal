import {readFileSync} from 'node:fs';import {spawnSync} from 'node:child_process';
const group=(name='held',runner='nodeTest',project='p',tests=['a.test.mjs','b.test.mjs'],at='manual')=>({name,runner,...project?{project}:{},tests,at});
const cfg=checks=>({nodeTest:[{name:'p',include:['*.test.mjs']},{name:'p2',include:['p2/*.mjs']}],checks});
const good=cfg([group(),group('other','nodeTest','p',['x.test.mjs'],'edit')]);
const bad=cfg([group('held','nodeTest','p',['a.test.mjs',7]),group('other','nodeTest','p',['x.test.mjs'],'edit')]);
const cases=[{text:JSON.stringify(bad)},{text:JSON.stringify(bad),good:JSON.stringify(good)},{text:JSON.stringify(bad),good:JSON.stringify(bad)},
{text:JSON.stringify({...bad,checks:[bad.checks[0],group('other','nodeTest','p',['b.test.mjs'],'edit')]}),good:JSON.stringify(bad)},
{text:JSON.stringify(bad),good:JSON.stringify(cfg([group('held','nodeTest','p2')]))},
{text:JSON.stringify(cfg([group('held','nodeTest',null,['a.test.mjs',7])])),good:JSON.stringify(cfg([group('held','vitest',null)]))},
{text:JSON.stringify(bad),good:JSON.stringify(cfg([group('previous')]))},
{text:JSON.stringify(cfg([group('held','nodeTest','p',['a.test.mjs'],'manual'),group('other','nodeTest','p',['b.test.mjs'],'edit')])),good:JSON.stringify(good)}];
const canonical=v=>JSON.stringify(v&&typeof v==='object'?Array.isArray(v)?v.map(x=>JSON.parse(canonical(x))):Object.fromEntries(Object.keys(v).sort().map(k=>[k,JSON.parse(canonical(v[k]))])):v);
function run(args){let r=spawnSync('cargo',args,{cwd:'rust',input:JSON.stringify(cases),encoding:'utf8',timeout:120000,maxBuffer:30e6});if(r.status!==0)throw Error(r.stderr);return r.stdout.trim().split('\n').map(l=>JSON.parse(l).out);}
const baseline=run(['run','-q','-j','6','-p','squeal-policy','--example','review1123']);
for(const m of JSON.parse(readFileSync('review-probes/mutants.json','utf8'))){const rows=run(['run','-q','-j','6','-p',m.name,'--example','review1123']);let changed=[];for(let i=0;i<rows.length;i++)if(canonical(rows[i].policy)!==canonical(baseline[i].policy)||canonical(rows[i].groups)!==canonical(baseline[i].groups))changed.push(i);console.log(JSON.stringify({kind:'mutation',...m,result:changed.length?'killed':'survived',changed,rows,baseline}));}
