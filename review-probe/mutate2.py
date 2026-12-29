import json
from pathlib import Path
import sys
base=Path('rust/crates')
cases={
 'publication':('squeal-daemon/src/registration/drive/host_slots.rs','notes::set(tx, &format!("slot-queue:{own}"), &rows.queued)?;','let _ = &rows.queued;'),
 'clear-empty':('squeal-daemon/src/registration/drive/host_slots.rs','self.wanted = rows;','if rows.queued.is_empty() { rows.queued=self.wanted.queued.clone(); } self.wanted = rows;'),
 'clear-stop':('squeal-daemon/src/registration/drive/host_slots.rs','self.wanted = Rows::default();','self.wanted = Rows { queued:self.wanted.queued.clone(), ..Rows::default() };'),
 'exact-key':('squeal-ps/src/model/worktrees.rs',"AND k.path=json_extract(f.value,'$.path') AND k.key=json_extract(f.value,'$.key')","AND k.path=json_extract(f.value,'$.path')"),
 'already-marked':('squeal-ps/src/model/worktrees.rs',"WHERE f.type='object' AND k.pending IS NULL","WHERE f.type='object'"),
 'distinct':('squeal-ps/src/model/worktrees.rs','SELECT DISTINCT k.project,k.path,k.key','SELECT k.project,k.path,k.key'),
 'second-look':('squeal-engine/src/assembly/slots.rs','if w.second\n                || !self.scheduler.waits_for_slot(w.group?)','if !self.scheduler.waits_for_slot(w.group?)'),
 'slot-filter':('squeal-engine/src/assembly/slots.rs','|| !self.scheduler.waits_for_slot(w.group?)','|| (false && !self.scheduler.waits_for_slot(w.group?))'),
 'inventory':('squeal-engine/src/assembly/slots.rs','|| !self.inventory.contains(w.id)','|| (false && !self.inventory.contains(w.id))'),
 'refusal-refresh':('squeal-engine/src/assembly/slots.rs','slots.refusals += 1;','slots.refusals += 0;'),
 'queue-cache':('squeal-daemon/src/registration/drive/host_slots.rs','rows.queued = if self.refusals == e.slot_refusals()','rows.queued = if true || self.refusals == e.slot_refusals()'),
}
guard=sys.argv[1];f,b,a=cases[guard];p=base/f;s=p.read_text();assert s.count(b)==1,(guard,s.count(b));p.write_text(s.replace(b,a));print(json.dumps(dict(guard=guard,file=str(p),before=b,after=a)))
