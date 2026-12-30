from pathlib import Path as P
import os
log=str(P(os.environ['TMPDIR'])/'tx')
def patch(p,a,b):
 p=P(p);s=p.read_text();assert s.count(a)==1,(p,a,s.count(a));p.write_text(s.replace(a,b.replace('@LOG@',log)))
# Observe SQLite's statement profile against this single code writer, unexpanded SQL only.
r='rust/crates/squeal-daemon/'
patch(r+'Cargo.toml','"bundled", "hooks"','"bundled", "hooks", "trace"')
patch(r+'src/writer/database.rs','        Ok(db)\n    }\n\n    pub fn validate',r'''        if self.kind==StoreKind::Code && std::path::Path::new("@LOG@-enabled").exists() {
            use rusqlite::trace::{TraceEvent,TraceEventCodes};
            use std::{collections::BTreeMap,io::Write,time::SystemTime};
            let mut rows = BTreeMap::<String,(i64,i64)>::new();
            // SAFETY: this observer runs synchronously on that same SQLite connection.
            #[allow(unsafe_code)]
            let ptr=unsafe{db.handle()} as usize;
            let mut out=std::fs::OpenOptions::new().append(true).create(true).open("@LOG@")?;
            #[allow(unsafe_code)]
            db.trace_v2(TraceEventCodes::SQLITE_TRACE_PROFILE,Some(move |ev:TraceEvent<'_>| {
                let TraceEvent::Profile(st,_) = ev else {return};
                let sql=st.sql();let sql=sql.trim_start();
                if sql.starts_with("INSERT") || sql.starts_with("UPDATE") || sql.starts_with("DELETE") {
                    let key=sql.split_whitespace().take(3).collect::<Vec<_>>().join("_").split('(').next().unwrap().to_string()+if sql.contains("SELECT") {"_select"} else {""};
                    let c=rows.entry(key).or_default(); c.0+=1; c.1+=unsafe{ffi::sqlite3_changes64(ptr as *mut ffi::sqlite3)};
                }
                if (sql.starts_with("COMMIT") || sql.starts_with("ROLLBACK")) && !rows.is_empty(){
                    let w=std::fs::read_to_string("/proc/thread-self/io").unwrap();
                    let n=w.split("wchar: ").nth(1).unwrap().lines().next().unwrap();
                    let now=SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_micros();
                    let values=rows.iter().map(|(key,(calls,rows))|format!("{key}:{calls}:{rows}")).collect::<Vec<_>>().join(" ");
                    writeln!(out,"{now} {n} {} {values}",sql.split_whitespace().next().unwrap()).unwrap(); rows.clear();
                }
            })).map_err(io::Error::other)?;
        }
        Ok(db)
    }

    pub fn validate''')
p='stable/plugins/claude-code/dist/cli/store-writer.mjs'
patch(p,'var GuardedWriter = class {',r'''import {readFileSync as rio, appendFileSync as logio} from 'node:fs';
const tally = new Map();
function probe(sql,changes) {
 const key=sql.trim().split(/\s+/).slice(0,3).join('_').split('(')[0]+(sql.includes('SELECT')?'_select':'');
 const count=tally.get(key)??[0,0];count[0]++;count[1]+=Number(changes);tally.set(key,count);
}
function doneio(){
 if(!tally.size)return;
 const n=rio('/proc/thread-self/io','utf8').match(/wchar: (\d+)/)[1];
 const now=Math.round((performance.timeOrigin+performance.now())*1000);
 logio('@LOG@',`${now} ${n} COMMIT ${Array.from(tally,([k,[c,n]])=>`${k}:${c}:${n}`).join(' ')}\n`);
 tally.clear();
}
var GuardedWriter = class {''')
patch(p,'this.#statement(sql).run(...params);','probe(sql,this.#statement(sql).run(...params).changes);')
patch(p,'this.#statement(MARK_WRITE).run(markKey(worktreeId), seq);','probe(MARK_WRITE,this.#statement(MARK_WRITE).run(markKey(worktreeId), seq).changes);')
patch(p,'      ended?.();\n    }\n  }\n  #statement(sql)', '      doneio();ended?.();\n    }\n  }\n  #statement(sql)')
# Direct statement observer also sees writes made locally before batched dispatch.
for bundle in ['squeal','store-writer']:
 p=P('stable/plugins/claude-code/dist/cli/'+bundle+'.mjs');s=p.read_text();prefix='''
import {StatementSync as ProbeStmt} from 'node:sqlite';
import {appendFileSync as probeAppend} from 'node:fs';
const probeRun=ProbeStmt.prototype.run;let probeFiles=0;
ProbeStmt.prototype.run=function(...params){
  const r=probeRun.apply(this,params);
  if(/into\\s+files\\b/i.test(this.sourceSQL)) {probeFiles+=Number(r.changes); if(probeFiles===1 || probeFiles%1000===0) probeAppend('@LOG@-files',String(probeFiles)+' '+process.pid+' '+this.sourceSQL.slice(0,20)+'\\n');}
  return r;
};
'''.replace('@LOG@',log);at=s.find('\n')+1 if s.startswith('#!') else 0;p.write_text(s[:at]+prefix+s[at:])
p='stable/plugins/claude-code/dist/cli/squeal.mjs'
patch(p,'    upsertMany(worktreeId, files7) {', '''    upsertMany(worktreeId, files7) {
      probeAppend('@LOG@-files','entries '+files7.length+' '+process.pid+'\\n');''')
