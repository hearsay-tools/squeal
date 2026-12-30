// Probe-only interception of shell installer filesystem calls. Product bytes stay pinned.
if(process.argv[1]==='-' && process.env.REVIEW_STAGE) {
 const fs=require('node:fs');
 const dest=process.env.REVIEW_STAGE;
 const put=fs.appendFileSync.bind(fs), log=process.env.REVIEW_TRACE;
 const rename=fs.renameSync.bind(fs), unlink=fs.unlinkSync.bind(fs), write=fs.writeFileSync.bind(fs);
 let journals=0;
 function step(s) {put(log,JSON.stringify({step:s,pid:process.pid})+'\n'); if(s===dest)process.kill(process.pid,'SIGKILL');}
 fs.renameSync=function(a,b){
   const r=rename(a,b);b=String(b);
   if(b.endsWith('/pending.json'))step(++journals===1?'first-journal':'full-journal');
   else if(b.endsWith('/previous.json'))step('history');
   else if(b.endsWith('/current'))step('current');
   else if(b.endsWith('/bin/squeal') || b.endsWith('/hooks/run')){
     const txt=fs.readFileSync(b,'utf8');step(txt.includes('if kill -0 ')?'sealed':'entrypoint');
   }
   return r;
 };
 fs.unlinkSync=function(p){
   if(String(p).endsWith('/pending.json'))step('before-journal-removal');
   const r=unlink(p);
   if(String(p).endsWith('/current'))step('current');
   return r;
 };
 if(dest==='enospc')fs.writeFileSync=function(p,data,...rest){
   const text=typeof data==='string' && rest[0]==='base64'?Buffer.from(data,'base64').toString():String(data);
   if(String(p).includes('/.squeal-') && text.includes('schemaVersion') && text.includes('changes')) {
     const e=Error('No space left on device (probe)');e.code='ENOSPC';throw e;
   }
   return write(p,data,...rest);
 };
}
