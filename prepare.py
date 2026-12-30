from pathlib import Path
import sys
head=sys.argv[1]!='base'
D=Path('rust/crates/squeal-daemon/tests')
def sub(filename,old,new):
 p=D/filename;s=p.read_text();assert old in s, old;p.write_text(s.replace(old,new))
# Exercise an ordinary absent name rather than a whole ignored subtree in the random hunt.
for f in ['hunt/steps.rs','hunt/world.rs']:sub(f,'.build/d','optional/d')
sub('hunt/mod.rs','    let settled = |what:', '''    for at in 0..2 {
        let id=h.trees[at].id.clone();
        let files=h.repo.read(|tx| {
            let mut rows=tx.prepare("SELECT test_files FROM runs WHERE worktree_id=? ORDER BY rowid")?;
            rows.query_map([&id],|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()
        });
        let keys=h.cold(at);
        let truth=world::truth(&h.root(at));
        for (name,k) in keys {eprintln!("FINAL {seed} {at} {name} {k} {}",truth[&name]);}
        for f in files {eprintln!("RAN {seed} {at} {f}");}
    }
    let settled = |what:''')
if head:sub('hunt/life.rs','            j.engine_mut().step(now, epoch()).unwrap();','''            if matches!(j.engine().pending(),Some((_,Write::Kept(..)))) {eprintln!("HUNT KEPT");}
            j.engine_mut().step(now, epoch()).unwrap();''')
p=D/'journal/growth.rs';p.write_text(p.read_text()+'\nmod review;\n')
s=Path('review.rs').read_text().replace('REVIEW_IS_KEPT','matches!(idle.j.engine().pending(),Some((_,Write::Kept(..))))' if head else 'false').replace('REVIEW_KEPT_COUNT','Write::Kept(..)=>kept.set(kept.get()+1),' if head else '')
(D/'journal/growth/review.rs').write_text(s)
sub('common/engine/journal.rs','Duration::from_secs(12)','Duration::from_secs(90)')
