const {DatabaseSync,StatementSync}=require('node:sqlite');
const proto=DatabaseSync.prototype,old=proto.exec,execute=StatementSync.prototype.run;
const counts=new WeakMap(),writes=new Map();
StatementSync.prototype.run=function(...args){
  const result=execute.call(this,...args);
  if(result.changes){
    const table=this.sourceSQL.match(/\b(?:INTO|UPDATE|FROM)\s+(\w+)/i)?.[1]??'other';
    if(table==='test_file_keys' && /INSERT OR REPLACE/i.test(this.sourceSQL) && args[3]===null){
      const wt='null:'+args[0]; writes.set(wt,(writes.get(wt)||0)+1);
    }
    writes.set(table,(writes.get(table)||0)+Number(result.changes));
  }
  return result;
};
proto.exec=function(sql,...args){
  const result=old.call(this,sql,...args);
  if(/commit/i.test(sql)) {
    const now=this.prepare('select total_changes() n').get().n;
    const rows=now-(counts.get(this)||0); counts.set(this,now);
    if(rows) require('fs').appendFileSync(process.env.PROBE,`rows ${rows}\ntables ${JSON.stringify(Object.fromEntries(writes))}\n`);
    writes.clear();
  }
  return result;
};
