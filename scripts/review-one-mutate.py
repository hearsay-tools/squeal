from pathlib import Path
import os
p=Path('rust/crates/squeal-engine/src/assembly/first.rs')
s=p.read_text()
unit=r"""
#[cfg(test)]
mod review_lifecycle {
 use super::*;
 fn pick()->Pick { Pick {paths:Arc::new(HashSet::new()),read:Arc::new([]),over:1,most:1} }
 #[test] fn review_pending_pick_dropped_on_edit() { let mut f=First{after_cut:Some(pick()),..First::default()};f.note_edit(std::iter::empty());assert!(f.after_cut.is_none()); }
 #[test] fn review_pending_pick_dropped_on_again() { let mut f=First{after_cut:Some(pick()),..First::default()};f.again();assert!(f.after_cut.is_none()); }
}
"""
mode=os.environ['MUTANT']
before=s
if mode=='edit':s=s.replace('pub fn note_edit(&mut self, changes: impl Iterator<Item = PathId>) {\n        self.after_cut = None;','pub fn note_edit(&mut self, changes: impl Iterator<Item = PathId>) {')
elif mode=='again':s=s.replace('pub fn again(&mut self) {\n        self.after_cut = None;','pub fn again(&mut self) {')
elif mode=='eligibility':
 a=s.index('            if unlisted\n');b=s.index('            pick\n',a);s=s[:a]+s[b:]
elif mode=='take':s=s.replace('let waiting = self.first.after_cut.take();','let waiting: Option<Pick> = None; self.first.after_cut = None;')
assert mode=='control' or s!=before, f'mutation did not apply: {mode}'
print(f'REVIEW_MUTATION_APPLIED mutant={mode} changed={s!=before}')
p.write_text(s+unit)
