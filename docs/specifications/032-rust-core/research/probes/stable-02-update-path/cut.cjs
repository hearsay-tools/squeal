// Run only inside the installer's Node process in the disposable test machine.
// Interrupt just after the selected operation, without changing its result.
const fs = require('node:fs');
const {CUT} = process.env;
function watch(owner, name, stage) {
  const real=owner[name];
  owner[name]=function(...args) {
    const answer=real.apply(this,args);
    const label=stage(...args);
    if (label && label.endsWith(CUT)) {
      fs.writeSync(2,'interrupted at '+CUT+'\n');
      process.kill(process.pid,'SIGKILL');
    }
    return answer;
  };
}
watch(fs,'copyFileSync',(_,path)=>path.endsWith('.tar.gz')?'archive':path.endsWith('/bin/squeal')?'staging':'');
watch(process,'kill',(_,signal)=>signal==='SIGTERM'?'stopping':'');
watch(fs,'renameSync',(_,path)=>path);
watch(fs,'unlinkSync',path=>path.endsWith('/pending.json')?'complete':'');
