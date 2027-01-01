'use strict';
const fs=require('node:fs'),util=require('node:util');
const [mode,form,variant]=process.argv.slice(2);
const full={recursive:true,force:true};
function err(e){return e&&[e.name,e.code,e.message,e.syscall,e.errno,e.path]}
function signature(f){return [f.name,f.length,!!f[util.promisify.custom]]}
function call(form,p,o){
 const result={trace:[]},trace=result.trace;let current=true;
 function done(e){result.error=err(e);result.frames=e?String(e.stack).split('\n').slice(1):[];return result}
 try{
  if(form==='sync'){result.value=String(fs.rmSync.call(null,p,o));trace.push('return');return done()}
  if(form==='cb'){
   let ok;const then=new Promise(r=>ok=r);
   const ret=fs.rm.call(null,p,o,function(e,...rest){trace.push('callback',current,arguments.length,this===undefined,String(e),...rest);ok(done(e))});
   trace.push('return',String(ret));current=false;queueMicrotask(()=>trace.push('micro'));return then;
  }
  const then=form==='promise'?fs.promises.rm.call(null,p,o):util.promisify(fs.rm)(p,o);
  trace.push('return',then instanceof Promise);
  const r=then.then(v=>{trace.push('resolved',String(v));return done()},e=>{trace.push('rejected');return done(e)});queueMicrotask(()=>trace.push('micro'));return r;
 }catch(e){trace.push('throw');return done(e)}
}
async function main(){
 if(mode==='table'){
  const table={meta:[fs.rm,fs.rmSync,fs.promises.rm,util.promisify(fs.rm)].map(signature)};
  for(const f of ['sync','cb','promise','promisify'])for(const kind of ['missing','file','empty','full','denied'])for(const force of [false,true])for(const recursive of [false,true])for(const maxRetries of [0,2]){
   const key=`${f}/${kind}/${+force}${+recursive}${maxRetries}`,d='t'+Object.keys(table).length;fs.mkdirSync(d);
   const p=d+'/item';if(kind==='file'||kind==='denied')fs.writeFileSync(p,'x');if(kind==='empty'||kind==='full')fs.mkdirSync(p);if(kind==='full')fs.writeFileSync(p+'/x','x');if(kind==='denied')fs.chmodSync(d,0o555);
   const r=await call(f,p,{force,recursive,maxRetries,retryDelay:1});r.stays=fs.existsSync(p);table[key]=r;if(kind==='denied')fs.chmodSync(d,0o755);
  }
  for(const f of ['sync','cb','promise','promisify'])for(const [id,p,o] of [['badPath',5,{}],['badFlag','z',{recursive:1}],['badRetry','z',{maxRetries:-1}]])table[f+'/'+id]=await call(f,p,o);
  return table;
 }
 if(mode==='time'){
  const t=process.hrtime.bigint();const result=await call(form,'d',full);return [Math.round(Number(process.hrtime.bigint()-t)/1e6),result.error??'ok',fs.existsSync('d')];
 }
 if(mode==='stack'){
  if(variant==='custom')Error.prepareStackTrace=(_,ss)=>'mapped '+ss.length;
  if(variant==='lockedHook')Object.defineProperty(Error,'prepareStackTrace',{value:()=> 'mapped',writable:false,configurable:false});
  if(variant==='limit')Object.defineProperty(Error,'stackTraceLimit',{value:5,writable:false});
  if(variant==='getter')Object.defineProperty(Error,'stackTraceLimit',{get(){return 5},configurable:true});
  if(variant==='freeze')Object.freeze(Error);
  if(variant==='map')require('source-map-support').install();
  if(variant==='none'){delete Error.prepareStackTrace;delete Error.stackTraceLimit}
  if(variant==='zero')Error.stackTraceLimit=0;
  const before=Error.prepareStackTrace,lim=Object.hasOwn(Error,'stackTraceLimit');
  const ret=await call(form,'d',full);
  return [ret.error??'ok',fs.existsSync('d'),before===Error.prepareStackTrace,lim===Object.hasOwn(Error,'stackTraceLimit')];
 }
 if(mode==='lib'){
  if(form==='fake'){const clock=require('@sinonjs/fake-timers').install();try{await fs.promises.rm('d',full)}finally{clock.uninstall()}}
  if(form==='extra')await require('fs-extra').remove('d');
  if(form==='graceful')await util.promisify(require('graceful-fs').rm)('d',full);
  if(form==='rimraf')await require('rimraf').rimraf('d');
  if(form==='memfs'){const m=require('memfs').fs;m.mkdirSync('/x');m.writeFileSync('/x/old','x');await m.promises.rm('/x',full);return [m.existsSync('/x'),fs.existsSync('d')]}
  return [fs.existsSync('d')];
 }
}
main().then(v=>console.log(JSON.stringify(v)),e=>console.log(JSON.stringify(err(e))));
