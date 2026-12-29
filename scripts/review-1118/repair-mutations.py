import pathlib,subprocess,sys
root=pathlib.Path('rust/crates/squeal-daemon/src');out=pathlib.Path(sys.argv[1])
files=['inventory/handover.rs','inventory/mod.rs','inventory/withheld.rs','results/inventory.rs','results/upgrade.rs','service/cleaner/removal.rs','inventory/walks.rs']
original={n:root.joinpath(n).read_text() for n in files}
cases={
 'donor-key':('inventory/handover.rs','AND k.key IS NOT NULL',''),
 'donor-owner':('inventory/handover.rs','AND t.updated_by=k.worktree_id',''),
 'unbound-hint':('inventory/handover.rs','w.key IS NULL OR',''),
 'early-batch':('results/inventory.rs','withdraw(&mut self.states, worktree, Some(project))?;','std::mem::take(&mut self.handover).finish(self.tx)?; withdraw(&mut self.states, worktree, Some(project))?;'),

 'decoded-graph':('inventory/walks.rs','prior[..written] == raw','{ let _ = written; true }'),
 'stream-complete':('inventory/walks.rs','status == TINFLStatus::Done','({ let _ = (status,TINFLStatus::Done); true })'),
 'stream-consumed':('inventory/walks.rs','read == stored.len()','{ let _ = read; true }'),
 'walk-environment':('inventory/walks.rs','r.get_ref(0)?.as_str()? == env','{ let _ = env; true }'),
 'successor-key':('inventory/handover.rs','WHERE key=?1 AND project=?2 AND path=?3','WHERE (?1 IS NULL OR 1) AND project=?2 AND path=?3'),
 'successor-project':('inventory/handover.rs','AND project=?2 AND path=?3 LIMIT 1','AND (?2 IS NULL OR 1) AND path=?3 LIMIT 1'),
 'successor-path':('inventory/handover.rs','AND path=?3 LIMIT 1','AND (?3 IS NULL OR 1) LIMIT 1'),
 'binding-key':('inventory/handover.rs','w.key=k.key AND','1 AND'),
 'binding-writer':('inventory/handover.rs','AND w.list_updated_by=t.updated_by',''),
 'binding-list-time':('inventory/handover.rs','AND w.list_updated_at=t.updated_at',''),
 'binding-record-time':('inventory/handover.rs','AND w.recorded_at=t.updated_at',''),
 'list-owner-update':('inventory/handover.rs','list.execute(args)?;','let _ = &mut list;'),
 'binding-owner-update':('inventory/handover.rs','bind.execute(args)?;','let _ = &mut bind;'),
 'timestamp':('inventory/handover.rs','UPDATE test_files SET updated_by=?1','UPDATE test_files SET updated_at=updated_at+1,updated_by=?1'),
 'root-route':('results/inventory.rs','handover.finish(tx)?;','let _ = handover;'),
 'file-route':('results/inventory.rs','handover.finish(tx)?;\n    Ok(changed)','let _ = handover;\n    Ok(changed)'),
 'batch-route':('results/inventory.rs','self.handover.finish(self.tx)','Ok(())'),
 'membership-route':('inventory/mod.rs','handover.finish_into(tx, mirror)?;','let _ = handover;'),
 'withheld-route':('inventory/withheld.rs','handover.finish_into(tx, mirror)?;','let _ = handover;'),
 'upgrade-route':('results/upgrade.rs','handover.finish(tx)','Ok(())'),
 'cleaner-route':('service/cleaner/removal.rs','handover.finish(tx)?;','let _ = handover;'),
}
for name,(file,old,new) in cases.items():
 if __import__('os').environ.get('REVIEW_REPAIR_MUTATION') and name not in __import__('os').environ['REVIEW_REPAIR_MUTATION'].split(','): continue
 assert old in original[file],(name,old)
 root.joinpath(file).write_text(original[file].replace(old,new,1))
 with out.joinpath('repair-mutation-'+name+'.log').open('w') as log:
  r=subprocess.run(['timeout','600','cargo','test','--manifest-path','rust/Cargo.toml','--locked','-j','6','-p','squeal-daemon','--features','dev-harness','--lib','review_handover_','--','--nocapture','--test-threads=1','--skip','process_death'],stdout=log,stderr=subprocess.STDOUT)
 t=out.joinpath('repair-mutation-'+name+'.log').read_text()
 print('MUTATION',name,'exit',r.returncode,'RED' if 'test result: FAILED' in t else 'SURVIVED' if r.returncode==0 else 'UNVERIFIED',flush=True)
 for n,s in original.items():root.joinpath(n).write_text(s)
