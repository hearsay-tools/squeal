import json
from pathlib import Path
import subprocess as sp

ROOT=Path('source').resolve()
M=[
 ('prelaunch-stop','rust/crates/squeal-cli/src/run/live.rs','allowed(&layout)?;','// mutation: omitted prelaunch stop check', 'until_start'),
 ('preregistration-stop','rust/crates/squeal-cli/src/run/live.rs','                allowed(&layout)?;','                // mutation: omitted preregistration stop check','until_start'),
 ('legacy-stop','rust/crates/squeal-cli/src/lifecycle/marks.rs','Ok(stop["at"].as_i64().is_some() && stop["untilStart"].as_bool() == Some(true))','Ok(false && stop["at"].as_i64().is_some() && stop["untilStart"].as_bool() == Some(true))','until_start'),
 ('local-bound','rust/crates/squeal-daemon/src/registration/drive/kept.rs','e.remote().is_none_or(|r| match r.cut()', 'e.remote().is_some_and(|r| match r.cut()', 'kept'),
 ('reserve-ready','rust/crates/squeal-daemon/src/registration/handle.rs','if self.last().is_ok_and(|o| o.ready && !o.quiet) || tickets.remote {','if true || self.last().is_ok_and(|o| o.ready && !o.quiet) || tickets.remote {','kept'),
 ('ticket-limit','rust/crates/squeal-daemon/src/registration/handle/mailbox/tickets.rs','if self.pending.len() >= 64 {','if self.pending.len() >= 6400 {','kept'),
 ('claim-removal','rust/crates/squeal-daemon/src/registration/handle/mailbox/tickets.rs','self.pending.retain(|t| t.id != id);','self.pending.retain(|t| t.id != id || true);','kept'),
 ('release-ready','rust/crates/squeal-daemon/src/registration/handle/mailbox/tickets.rs','if !listed {','if false && !listed {','kept'),
 ('client-grace','rust/crates/squeal-daemon/src/registration/handle/mailbox/tickets.rs','>= Duration::from_secs(2)','>= Duration::from_secs(0)','kept'),
 ('release-once','rust/crates/squeal-daemon/src/registration/handle/mailbox/tickets.rs','ready.push(pending.remove(i).run);','ready.push(pending[i].run.clone()); i += 1;','kept'),
 ('selection-stamp','rust/crates/squeal-daemon/src/registration/drive/kept/narrow.rs','if previous.stamp != stamp || &previous.run != run {','if false && (previous.stamp != stamp || &previous.run != run) {','kept'),
 ('source-key','rust/crates/squeal-daemon/src/registration/drive/kept/narrow.rs','let Some(walk) = analysis.walks(&file, f.key) else {','let Some(walk) = analysis.walks(&file, "wrong-key") else {','kept'),
 ('narrow-current','rust/crates/squeal-daemon/src/registration/drive/kept/narrow.rs','.filter(|f| !f.current)','.filter(|f| f.current)','kept'),
]
for name,file,old,new,group in M:
    path=ROOT/file;original=path.read_text()
    assert old in original,(name,old)
    path.write_text(original.replace(old,new,1))
    args=['cargo','test','--locked','-j','6','-p','squeal-cli','--test','cli',f'run::{group}::','--']
    if group=='kept':args+=['--ignored']
    args+=['--test-threads=1']
    try:
        result=sp.run(args,cwd=ROOT/'rust',stdout=sp.PIPE,stderr=sp.STDOUT,text=True,timeout=240)
        print(json.dumps({'mutation':name,'file':file,'old':old,'new':new,'code':result.returncode,
                          'outcome': 'SURVIVED' if result.returncode==0 else 'BUILD_ERROR' if 'could not compile' in result.stdout else 'KILLED',
                          'output':result.stdout}),flush=True)
    except sp.TimeoutExpired as e:
        print(json.dumps({'mutation':name,'outcome':'UNVERIFIED_TIMEOUT','output':str(e.stdout)}),flush=True)
    finally:path.write_text(original)
