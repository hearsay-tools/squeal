if(process.argv[1]==='-' && process.env.UNSEEN) {
 const cp=require('node:child_process'),fs=require('node:fs');const orig=cp.spawnSync, exec=cp.execFileSync;
 const {HOME,UNSEEN,KILL}=process.env; let fired=false,scans=0;
 function interrupt(at){
   if(KILL!==at)return;
   fs.writeFileSync(HOME+'/interrupted',at);
   process.kill(process.pid,at==='between'?'SIGINT':'SIGKILL');
 }
 const write=process.stderr.write;
 process.stderr.write=function(txt,...rest){
   const result=write.call(this,txt,...rest);
   if(txt.includes('retrying')){
     const check=orig('python3',['-c',`import fcntl, os, sys
for path in sys.argv[1:]:
 fd=os.open(path,os.O_RDONLY);fcntl.flock(fd,fcntl.LOCK_EX|fcntl.LOCK_NB);os.close(fd)`,HOME+'/native',HOME+'/r/.git/squeal/daemon-launch.lock']);
     if(check.status!==0 || fs.existsSync(HOME+'/native/pending.json')) throw Error('locks or journal remain');
     interrupt('between');
   }
   return result;
 };
 cp.execFileSync=function(tool,args,opts){
   const r=exec(tool,args,opts);
   if(tool==='ps' && args.includes('pid=,args=')) interrupt('scan'+(++scans));
   return r;
 };
 cp.spawnSync=function(tool,args,opts){
   const r=orig(tool,args,opts);
   if(!fired && r.status===0 && (tool==='flock' || tool==='/usr/bin/perl')) {
     fired=true;
     const o=orig(HOME+'/bin/squeal',['start'],{cwd:UNSEEN,env:{...process.env,NODE_OPTIONS:''},encoding:'utf8',timeout:15000});
     fs.writeFileSync(HOME+'/seam',JSON.stringify({rc:o.status,out:o.stdout,err:o.stderr}));
   }
   return r;
 };
}
