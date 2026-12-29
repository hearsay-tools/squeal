import {readFileSync,writeFileSync,mkdtempSync} from 'node:fs';
import {spawnSync} from 'node:child_process';
import {tmpdir} from 'node:os';import {join} from 'node:path';
// Reuse exactly the round-1 generator. Imports and observation loop are removed, not its inputs.
let src=readFileSync('review-probes/random.mjs','utf8');let generator=src.slice(src.indexOf('let seed='),src.indexOf('const root=mkdtempSync'));
const cases=Function(generator+'return cases;')();
const canonical=v=>JSON.stringify(v&&typeof v==='object'?Array.isArray(v)?v.map(x=>JSON.parse(canonical(x))):Object.fromEntries(Object.keys(v).sort().map(k=>[k,JSON.parse(canonical(v[k]))])):v);
function rust(bin,rows){const p=spawnSync(bin,{input:JSON.stringify(rows),encoding:'utf8',timeout:120000,maxBuffer:40e6});if(p.status!==0)throw Error(p.stderr);return p.stdout.trim().split('\n').map(l=>JSON.parse(l).out);}
const old=rust('./review-bin/old/review1123',cases),fresh=rust('./review-bin/new/review1123',cases),recorded=JSON.parse(readFileSync('review-probes/round1-policy.json','utf8'));
let differences=0,unexpected=0,oldDrift=0;
for(let i=0;i<cases.length;i++){
 const o={policy:old[i].policy,groups:old[i].groups},n={policy:fresh[i].policy,groups:fresh[i].groups};
 const prior={policy:recorded[i].policy,groups:recorded[i].groups};
 const drift=canonical(o)!==canonical(prior);if(drift)oldDrift++;
 const differs=canonical(o)!==canonical(n);if(differs)differences++;
 const selector=cases[i].edits==='partial-selector'||cases[i].edits.some?.(e=>e.p?.join('.')==='checks.0.tests')||i===600;
 if(differs&&!selector)unexpected++;
 console.log(JSON.stringify({kind:'policy-delta',i,edits:cases[i].edits,text:cases[i].text,old:old[i],new:fresh[i],differs,selector,oldDrift:drift}));
}
console.log(JSON.stringify({kind:'policy-summary',rows:cases.length,differences,unexpected,oldDrift}));
writeFileSync('review-probes/policy-cases.json',JSON.stringify(cases));
if(unexpected||oldDrift)process.exitCode=1;
