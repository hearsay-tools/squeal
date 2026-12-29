import json,subprocess,time
from pathlib import Path
P='rust/crates/'
guards=[
('zero-files','squeal-cli/src/warmup/mod.rs','if total == 0 {','if false {'),
('completion-revision','squeal-cli/src/warmup/mod.rs','if at != rev && complete {','if false {'),
('inventory-revision','squeal-cli/src/warmup/mod.rs','if sample["revision"] != rev || sample["total"] != total {','if false {'),
('abandoned','squeal-cli/src/warmup/mod.rs','if !complete && unsaved.is_none() && failed_runner::why(root, &obs).is_none() {','if false {'),
('reported-cut','squeal-cli/src/warmup/mod.rs','if crate::status_wait::same_cut(&sample, &told)','if true'),
('confirmed-cut','squeal-cli/src/warmup/mod.rs','if crate::status_wait::same_cut(&sample, &confirmed) {','if true {'),
('receipt-revision','squeal-cli/src/status_wait/live/warmup.rs','!id.is_empty() && receipt["revision"] == revision','!id.is_empty()'),
('checkpoint-owner','squeal-cli/src/status_wait/live/warmup.rs','if owner != worktree_id_for(&self.root)? || row.lane.is_some() {','if false {'),
('summary-checkpoint','squeal-cli/src/warmup/summary.rs','checkpoint.is_some() && v["checkpoint"].as_str() == checkpoint','checkpoint.is_some()'),
('no-checkpoint-join','squeal-daemon/src/registration/drive/checkpoint.rs','&& !warm\n                && active.warmup.is_none()','&& true'),
('busy-admission','squeal-daemon/src/registration/drive/checkpoint.rs','if covering.is_none() && (self.busy() || (force && c.running)) {','if false {'),
('run-checkpoint-affinity','squeal-daemon/src/registration/drive/checkpoint/slot.rs','if !e.pending_warmup(&active.id) {','if false {'),
('read-selection','squeal-daemon/src/registration/drive/checkpoint/warmup.rs','if !selected.get(&file).is_some_and(|i| i.asked) {','if false {'),
('read-cap','squeal-daemon/src/registration/drive/checkpoint/warmup.rs','paths.truncate(50);','paths.truncate(5000);'),
('reads-current-run','squeal-daemon/src/registration/drive/checkpoint/warmup.rs','if active.selected.get(file).and_then(|i| i.run.as_ref()) == Some(run) {','if true {'),
('first-run-only','squeal-engine/src/assembly/run/warmup.rs','|w| !w.second','|_w| true'),
('accepted-only','squeal-engine/src/assembly/run/warmup.rs','.filter(|f| f.decision == Decision::Accepted)','.filter(|_f| true)'),
('path-valid','squeal-engine/src/assembly/run/warmup.rs','if crate::paths::validate(path.as_bytes()).is_err() {','if false {'),
('declared-input','squeal-engine/src/assembly/run/warmup.rs','&& (inputs.contains(&id) || self.keying.observed_path(&self.ledger, &file, id))','&& false'),
('really-ignored','squeal-engine/src/assembly/run/warmup.rs',"names.retain(|p| ignored.contains(p.trim_end_matches('/')));",'names.retain(|_p| true);'),
('incomplete-listing','squeal-engine/src/keying/policy/unmatched.rs','if self.short[i].is_none() {','if true {'),
('unlisted-project','squeal-engine/src/keying/policy/unmatched.rs','if missing.iter().any(|dir| key == *dir || under(&key, dir)) {','if false {'),
('matched-glob','squeal-engine/src/keying/policy/unmatched.rs','if !seen {','if true {'),
('matched-test','squeal-engine/src/keying/policy/unmatched.rs','if !read.closures.is_empty() && !self.rules[i].test_seen {','if !read.closures.is_empty() {'),
('notes-memo','squeal-daemon/src/registration/drive/config/inputs.rs','if self.0.as_deref() == Some(current) {','if false {'),
('notes-cap','squeal-daemon/src/registration/drive/config/inputs.rs','.take(20)','.take(2000)'),
('clear-hint','squeal-daemon/src/registration/drive/config/inputs.rs','texts.iter().any(|t| t == s) && seen.insert(s.to_owned())','seen.insert(s.to_owned())'),
]
tests={
 'zero-files':'no_files_cannot',
 'completion-revision':'warmup_requires_its_own',
 'abandoned':'warmup_requires_its_own',
 'checkpoint-owner':'warmup_requires_its_own',
 'summary-checkpoint':'a_tracked_read',
 'really-ignored':'a_tracked_read',
 'no-checkpoint-join':'a_second_warmup',
 'busy-admission':'a_second_warmup',
 'first-run-only':'warmup_cannot_claim',
}
for name,file,old,new in guards:
 if name not in tests: continue
 p=Path(P+file);original=p.read_text();assert old in original,name
 mode=['-p','squeal-engine','--test','assembly','--','--ignored'] if name=='first-run-only' else ['-p','squeal-cli','--test','cli','--']
 try:
  p.write_text(original.replace(old,new,1));
  print('MUTANT',name,flush=True)
  subprocess.run(['uptime']);
  r=subprocess.run(['timeout','200','cargo','test','--locked','-j','6',*mode,tests[name],'--nocapture','--test-threads=1'],cwd='rust',capture_output=True,text=True)
  print(r.stdout, r.stderr, flush=True)
  print('OUTCOME',name,r.returncode,'killed' if r.returncode==101 and 'test result: FAILED' in r.stdout else 'check',flush=True)
 finally:p.write_text(original)
