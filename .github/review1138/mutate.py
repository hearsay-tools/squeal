import pathlib, sys
name=sys.argv[1]
rules={
 'publish':('squeal-daemon/src/ledger/merge.rs','if last == Some(now) || (ledger.head().is_none() && now.is_empty()) {','if true {'),
 'clear':('squeal-daemon/src/ledger/merge.rs','tx.execute("DELETE FROM meta WHERE key=?", [key])?;','let _ = key;'),
 'identity':('squeal-daemon/src/ledger/merge.rs','let (since, revision) = first.unwrap_or((self.since, revision));','let _ = first; let (since, revision) = (self.since, revision);'),
 'noop':('squeal-daemon/src/ledger/revision.rs','self.merge.is_none()\n            && self.updates.is_empty()','self.updates.is_empty()'),
 'poll':('squeal-engine/src/assembly/drive.rs','if self.merge_observed() && now >= self.next_merge_poll {','if false && self.merge_observed() && now >= self.next_merge_poll {'),
 'index':('squeal-engine/src/listing/git.rs','last.is_none() || index(&self.repo.root).as_ref() != last','let _ = last; false'),
 'refresh':('squeal-daemon/src/registration/drive/refresh.rs','|| (matches!(call.command, Command::Refresh(_)) && j.engine().merge_observed())','|| (false && matches!(call.command, Command::Refresh(_)) && j.engine().merge_observed())'),
 'hook':('squeal-hooks/src/header/holds.rs','let merge = alive && self.holds.iter().any(|h| matches!(h, Hold::Merge { .. }));','let merge = false;'),
 'live':('squeal-states/src/lib.rs','let start = live_started.or_else(|| inputs.daemon.alive().then_some(w.registered_at));','let _ = w; let start = live_started;'),
 'wait':('squeal-cli/src/status_wait/mod.rs','} else if yes(&obs["conflict"])','} else if false && yes(&obs["conflict"])'),
 'revision':('squeal-cli/src/status_wait/mod.rs','&& obs["revision"] == status["revision"]','&& true'),
 'holds':('squeal-cli/src/status_wait/mod.rs','&& store.holds().as_ref() == Some(&selected.holds)','&& true'),
 'unchanged':('squeal-cli/src/status_wait/mod.rs','&& store.unchanged(&selected)','&& true'),
}
file,old,new=rules[name]
p=pathlib.Path('rust/crates')/file
s=p.read_text()
assert old in s,(name,old)
p.write_text(s.replace(old,new,1))
print('MUTATION',name,file,repr(old),'=>',repr(new))
