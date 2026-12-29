"""One independent mutation of each named acquisition/lifetime/wake guard."""
import json
from pathlib import Path
import sys

guard = sys.argv[1]
base = Path('rust/crates')
cases = {
    'take-hook': ('squeal-engine/src/assembly/slots.rs',
                  'if self.config.limits(index).get("maxParallel").is_none() {', 'if true {'),
    'flight-lifetime': ('squeal-engine/src/assembly/run/launch.rs',
                        'let group_slots = std::mem::take(&mut self.slots.held);',
                        'self.slots.held.clear(); let group_slots = Vec::new();'),
    'terminal-release': ('squeal-engine/src/assembly/run/poll.rs',
                         'f.group_slots.clear();',
                         'std::mem::forget(std::mem::take(&mut f.group_slots));'),
    'local-reservation': ('squeal-daemon/src/registration/slots.rs',
                          'if let Some(other) = local.get(&path) {',
                          'if let Some(other) = local.get(&path).filter(|_| false) {'),
    'user-scope': ('squeal-daemon/src/registration/slots.rs',
                   'clone: (!user).then(|| owner.pool.scratch.clone()),',
                   'clone: {let _ = user; Some(owner.pool.scratch.clone())},'),
    'error-closed': ('squeal-daemon/src/registration/slots.rs',
                     'Err(e) => GroupSlot::Waiting {',
                     'Err(e) if {let _ = &e; true} => GroupSlot::Taken(vec![Box::new(())]), Err(e) => GroupSlot::Waiting {'),
    'retry-clock': ('squeal-scheduler/src/groups.rs',
                    'Some(now.saturating_add(1_000))', 'Some(now)'),
    'zero-refusal': ('squeal-scheduler/src/groups.rs',
                     'if count == 0 {', 'if false && count == 0 {'),
    'partial-width': ('squeal-scheduler/src/groups.rs',
                      'queue.truncate(count);', 'let _ = count;'),
    'synthetic-quiet': ('squeal-engine/src/assembly/quiet.rs',
                        'let step = if synthetic {', 'let step = if false && synthetic {'),
    'fair-turn': ('squeal-daemon/src/registration/slots.rs',
                  'let defer = self.turns.yields(group, checked.path());',
                  'let defer = self.turns.yields(group, checked.path()).map(|_| false);'),
    'cancel-lifetime': ('squeal-engine/src/assembly/run/flight.rs',
                        'if self.request(hosts, now, budget, CancelCause::Stop)? {',
                        'self.group_slots.clear(); if self.request(hosts, now, budget, CancelCause::Stop)? {'),
    'lost-lifetime': ('squeal-engine/src/assembly/run/poll.rs',
                      'if !f.lost_or_not_started() {', 'if true {'),
}
file, before, after = cases[guard]
path = base / file
text = path.read_text()
assert text.count(before) == 1, (guard, text.count(before))
path.write_text(text.replace(before, after))
print(json.dumps({'guard': guard, 'file': str(path), 'before': before, 'after': after}))
