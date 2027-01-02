// node sum.mjs <file with the JSON lines of early.mjs>
import {readFileSync} from 'node:fs';
const all=readFileSync(process.argv[2],'utf8').split('\n').filter(x=>x.startsWith('{')).map(x=>JSON.parse(x)),by=new Map();
for(const o of all){const k=[o.scene,o.ask,o.arm].join(' ');by.set(k,[...(by.get(k)??[]),o])}
const span=(x)=>{x=x.filter(n=>n!==undefined).sort((a,b)=>a-b);return x.length?`${(x[0]/1e3).toFixed(1)}-${(x[x.length>>1]/1e3).toFixed(1)}-${(x.at(-1)/1e3).toFixed(1)} s (${x.length})`:'never'};
const count=(l)=>Object.entries(l.reduce((m,x)=>(m[x]=(m[x]??0)+1,m),{})).map(([k,n])=>`${k} x${n}`).join(', ');
console.log('scene ask arm | first answer | it came at | no pass said from | failure said at');
for(const [k,l] of [...by].sort())console.log(`${k} | ${count(l.map(o=>o.broken?'broken':`${o.answer} exit ${o.exit}`))} | ${span(l.map(o=>o.at))} | ${span(l.map(o=>o.doubt))} | ${span(l.map(o=>o.truth))}${l.some(o=>o.later)?' | later '+count(l.filter(o=>o.later).map(o=>o.later)):''}${l.some(o=>o.hand===0)?' | BY HAND GREEN':''}`);
