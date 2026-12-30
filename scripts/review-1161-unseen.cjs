if(process.argv[1]==='-' && process.env.REVIEW_UNSEEN) {
 const cp=require('node:child_process'),fs=require('node:fs');const orig=cp.spawnSync, exec=cp.execFileSync;let fired=false;
 cp.execFileSync=function(tool,args,opts){
   const r=exec(tool,args,opts);
   if(!fired && process.env.REVIEW_CENSUS && tool==='ps' && args.includes('pid=,args=')){
     fired=true;
     const o=orig(process.env.HOME+'/bin/squeal',['start'],{cwd:process.env.REVIEW_UNSEEN,env:{...process.env,NODE_OPTIONS:''},encoding:'utf8',timeout:15000});
     fs.writeFileSync(process.env.REVIEW_TRACE,JSON.stringify({rc:o.status,out:o.stdout,err:o.stderr,seam:'after-initial-census'}));
   }
   return r;
 };
 cp.spawnSync=function(tool,args,opts){
   const r=orig(tool,args,opts);
   if(!fired && r.status===0 && (tool==='flock' || tool==='/usr/bin/perl')) {
     fired=true;
     const o=orig(process.env.HOME+'/bin/squeal',['start'],{cwd:process.env.REVIEW_UNSEEN,env:{...process.env,NODE_OPTIONS:''},encoding:'utf8',timeout:15000});
     fs.writeFileSync(process.env.REVIEW_TRACE,JSON.stringify({rc:o.status,out:o.stdout,err:o.stderr}));
   }
   return r;
 };
}
