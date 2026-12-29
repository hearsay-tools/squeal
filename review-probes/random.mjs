import {mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {spawnSync} from 'node:child_process';
import {loadPolicy} from '../stable-tag/src/core/daemon/policy.ts';
import {resolveGroups,groupOf} from '../stable-tag/src/core/daemon/check-groups.ts';
let seed=11231125; const rand=()=>((seed=(Math.imul(seed,1664525)+1013904223)>>>0)/4294967296);
const base={nodeTest:[{name:'p',include:['*.test.mjs'],exclude:['hidden/**'],env:{MODE:'test'}}],checks:[{name:'held',runner:'nodeTest',project:'p',tests:['a.test.mjs','b.test.mjs'],at:'manual',limits:{maxParallel:1}},{name:'commit',runner:'vitest',tests:['*.test.ts'],at:'commit'}],inputs:['data/**'],runtimeFiles:[{project:'p',tests:['*.test.mjs'],paths:['config.env']}],env:{allowlist:['MODE']},vitest:{exclude:['hidden/**']},slow:{include:['slow/**'],trigger:'idle'},runner:{tierSize:2,timeoutMs:1000},remote:{allowed:false},store:{retentionDays:3,maxSizeMb:256}};
const paths=[['checks',0,'at'],['checks',0,'tests'],['checks',0,'limits','maxParallel'],['checks',0,'description'],['checks',0,'project'],['checks',1,'at'],['inputs'],['runtimeFiles'],['env','allowlist'],['nodeTest',0,'include'],['nodeTest',0,'prepare'],['vitest','exclude'],['remote','allowed'],['slow','trigger'],['slow','include'],['store','maxSizeMb'],['runner','tierSize'],['nodeTest',0,'env'],['checks',0,'after'],['checks',0,'unknown'],['pytest'],['jest'],['containers']];
const bad=[null,true,7,'wrong',{},[],['a.test.mjs',7],['['],{command:[]}];
let cases=[];
for(let i=0;i<600;i++) {let c=structuredClone(base), edits=[];for(let k=0;k<1+(rand()<.3?1:0);k++){let p=paths[Math.floor(rand()*paths.length)],v=bad[Math.floor(rand()*bad.length)],o=c;for(let j=0;j<p.length-1;j++)o=o[p[j]];o[p.at(-1)]=v;edits.push({p,v});}cases.push({text:JSON.stringify(c),good:JSON.stringify(base),edits});}
// Deliberate partial-selector hole after a prior good manual policy.
cases.push({text:JSON.stringify({...base,checks:[{...base.checks[0],tests:['a.test.mjs',7]}]}),good:JSON.stringify(base),edits:['partial-selector']});
const root=mkdtempSync(join(tmpdir(),'stable-policy-'));
const rust=spawnSync('./rust/target/debug/examples/review1123',{input:JSON.stringify(cases),encoding:'utf8',timeout:120000,maxBuffer:40e6});
if(rust.status!==0) throw new Error(rust.stderr);
const rows=rust.stdout.trim().split('\n').map(JSON.parse);
let same=0,diff=0;
for(let i=0;i<cases.length;i++) {writeFileSync(join(root,'squeal.config.json'),cases[i].text);let s=loadPolicy(root),groups=resolveGroups(s.policy);let selected=[['p','a.test.mjs','nodeTest'],['p','b.test.mjs','nodeTest'],['','a.test.ts','vitest'],['','b.test.ts','vitest']].map(([project,path,runner])=>{let g=groupOf(groups,{kind:'test',runner,project,path,slow:false});return{project,file:path,group:g?.name,at:g?.at};});let r=rows[i].out;let equal=JSON.stringify(s.policy)===JSON.stringify(r.policy);equal?same++:diff++;console.log(JSON.stringify({kind:'random',i,edits:cases[i].edits,text:cases[i].text,stable:{policy:s.policy,problems:s.problems,groups:selected},rust:r,equal}));}
console.log(JSON.stringify({kind:'summary',files:cases.length,same,diff}));rmSync(root,{recursive:true});
