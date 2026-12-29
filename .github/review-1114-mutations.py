import json, os, pathlib, subprocess
root = pathlib.Path.cwd()
engine = root/'crates/squeal-engine/src/assembly/remote'
ps = root/'crates/squeal-ps/src'
states = root/'crates/squeal-states/src/commit.rs'
cases = [
 ('initial-debt',engine/'mod.rs','|| (!self.can_list_dormant() && self.unlisted_debt())','|| false','daemon','remote::dormant::restart::queued_automatic_wakes_without_listing'),
 ('list-before-wake',engine/'mod.rs','!self.can_list_dormant() && self.unlisted_debt()','self.unlisted_debt()','daemon','remote::dormant::stored_hit_stays_dormant'),
 ('listed-debt',engine/'dormant/mod.rs','fill || self.owed.contains_key(f)','fill','daemon','remote::dormant::restart::abandoned_claim_wakes_after_listing'),
 ('listed-manual',engine/'dormant/mod.rs','&& !self.manual(f)','&& true','daemon','remote::dormant::restart::manual_only_does_not_wake'),
 ('unlisted-presence',engine/'wake.rs','matches!(self.ledger.hash(id), crate::revision::Content::Present(_))','true','daemon','remote::dormant::restart::absent_file_does_not_wake'),
 ('unlisted-manual',engine/'wake.rs','&& !self.manual(file)','&& true','daemon','remote::dormant::restart::manual_only_does_not_wake'),
 ('listing-error-fallback',engine/'dormant/mod.rs','if self.unlisted_debt()','if false','daemon','remote::dormant::'),
 ('manual-classification',ps/'model/worktrees.rs','group.at == "manual"','false','ps','worktrees::on_request_is_not_pending_in_the_tree_or_total'),
 ('active-checkpoint',ps/'model/worktrees.rs','queued.retain(|file| !asked.contains(file));','queued.retain(|_| true);','ps','worktrees::a_checkpoint_only_asks_for_its_own_manual_files'),
 ('lease-reason',ps/'model/worktrees.rs','summary.lease_wait.is_some()','false','ps','worktrees::'),
 ('dormant-reason',ps/'model/worktrees.rs','summary.dormant','false','ps','worktrees::a_remote_wait_is_named_only_for_matching_pending_work'),
 ('connecting-reason',ps/'model/worktrees.rs','Some(RemoteState::Connecting) => Some("remote starting")','Some(RemoteState::Connecting) => None','ps','worktrees::a_checkpoint_only_asks_for_its_own_manual_files'),
 ('sleeping-reason',ps/'model/worktrees.rs','Some(RemoteState::Sleeping) => Some("remote asleep")','Some(RemoteState::Sleeping) => None','ps','worktrees::'),
 ('json-field',ps/'snapshot/json_daemon.rs','fields.insert("onRequest", d.work.on_request);','fields.insert("onRequest", Value::Null);','ps','worktrees::on_request_is_not_pending_in_the_tree_or_total'),
 ('total-on-request',ps/'snapshot/shape_daemons.rs','shown.on_request = sum(served, |w| w.on_request);','shown.on_request = None;','ps','worktrees::on_request_is_not_pending_in_the_tree_or_total'),
 ('text-on-request',ps/'render/table.rs','if requested > 0.0','if false','ps','worktrees::on_request_is_not_pending_in_the_tree_or_total'),
 ('lint-final',states,'if *updated {','if false {','states','commit::final_lint_progress_is_a_snapshot_not_live_activity'),
]
flags={'daemon':['-p','squeal-daemon','--features','dev-harness','--test','store_and_engine'], 'ps':['-p','squeal-ps','--test','native'],'states':['-p','squeal-states','--lib']}
for name,path,old,new,kind,test in cases:
 original=path.read_text()
 assert original.count(old)==1,(name,original.count(old))
 try:
  path.write_text(original.replace(old,new))
  p=subprocess.run(['cargo','test','--locked','-j','6',*flags[kind],'--no-run','--message-format=json'],capture_output=True,text=True)
  if p.returncode:
   print('MUTATION,'+name+',BUILD_ERROR',flush=True); print(p.stderr[-4000:],flush=True); continue
  artifacts=[json.loads(line) for line in p.stdout.splitlines() if line.startswith('{')]
  exe=[a['executable'] for a in artifacts if a.get('reason')=='compiler-artifact' and a.get('profile',{}).get('test') and a.get('executable')][-1]
  args=[exe,test,'--nocapture','--test-threads=1','--skip','review::','--skip','review_mixed::']
  if kind=='daemon': args+=['--ignored']
  out=subprocess.run(args,capture_output=True,text=True)
  status='KILLED' if out.returncode else 'SURVIVED'
  print(f'MUTATION,{name},{status},exit={out.returncode},author_filter={test}',flush=True)
  for line in (out.stdout+'\n'+out.stderr).splitlines():
   if any(x in line for x in ['test result:','panicked','FAILED','left:','right:']): print(line,flush=True)
 finally: path.write_text(original)
