import os, pathlib
root=pathlib.Path(os.environ['SOURCE'])/'rust/crates'
name=os.environ['VERSION']
mutations={
 'hold':('squeal-cli/src/status_wait/ask.rs','if f.left() {','if false {'),
 'ask':('squeal-cli/src/status_wait/ask.rs','f.named && !f.left()','f.named'),
 'counts':('squeal-cli/src/status_wait/decision.rs','sel.files.iter().filter(|f| !f.left())','sel.files.iter()'),
 'phases':('squeal-cli/src/status_wait/selection.rs','f.state != Validity::Current\n                && f.row.pending != Some(squeal_store::repos::PendingPhase::Running)','!matches!(f.state, Validity::Current | Validity::Pending)'),
 'baseline':('squeal-engine/src/assembly/status.rs','if !file.current && matches!(file.phase, None | Some(Phase::Unknown)) {','if false {'),
 'awaits':('squeal-cli/src/status_wait/phases.rs','_ if row["awaitsMoment"].as_bool() == Some(true)','"queued" if row["awaitsMoment"].as_bool() == Some(true)'),
 'current':('squeal-cli/src/status_wait/selection.rs','if f.state == Validity::Current {','if false {'),
 'failures':('squeal-cli/src/status_wait/decision.rs','!f.left()\n                            && c["project"]','c["project"]'),
 'snapshot':('squeal-cli/src/status_wait/selection.rs','if !wait && f.left() {','if false {'),
}
if name in mutations:
 p,a,b=mutations[name]; path=root/p; text=path.read_text(); assert a in text,(name,a); path.write_text(text.replace(a,b,1)); print('MUTATION',name)
