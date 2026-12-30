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
s=s.replace('REVIEW_FLOOD_KEPT','matches!(w,Write::Kept(..))' if head else 'false')
(D/'journal/growth/review.rs').write_text(s)
sub('common/engine/journal.rs','Duration::from_secs(12)','Duration::from_secs(90)')
sub('../src/inventory/made.rs','impl Made {','''impl Made {
    pub(crate) fn review_lists(&self)->std::collections::BTreeMap<String,String> {
       self.lists.iter().map(|(f,(l,_))|(f.path.clone(),self.names.text(l))).collect()
    }''')
sub('../src/journal/mod.rs','impl Journal {','''impl Journal {
    pub fn review_lists(&self)->std::collections::BTreeMap<String,String> {self.made.borrow().review_lists()}''')
sub('hunt/mod.rs','    cold: Option<Cold>,','    cold: Option<Cold>,\n    lists: Keys,')
sub('hunt/mod.rs','            cold: None,','            cold: None, lists:Keys::new(),')
sub('hunt/mod.rs','        life.end();','        self.lists=life.journal().review_lists();\n        life.end();')
sub('hunt/mod.rs','        let keys=h.cold(at);','''        let first=h.trees[at].journal().review_lists();
        h.trees[at].look();assert!(h.settle(at));
        let warm=h.trees[at].journal().review_lists();
        if warm!=first {eprintln!("REFRESH {seed} {at} {:?} -> {:?}",first.get("pick.test.mjs"),warm.get("pick.test.mjs"));}
        h.cold=None;
        let keys=h.cold(at);
        let cold=&h.lists;
        let shared=h.repo.read(|tx|{
            let mut rows=tx.prepare("SELECT t.path,t.closure_paths FROM test_files t JOIN test_file_keys own USING(project,path) LEFT JOIN test_file_keys k ON k.worktree_id=t.updated_by AND k.project=t.project AND k.path=t.path WHERE own.worktree_id=?1 AND (t.updated_by=?1 OR k.key=own.key)")?;
            rows.query_map([&id],|r|Ok((r.get(0)?,r.get(1)?)))?.collect::<rusqlite::Result<Keys>>()
        });
        let diff:Vec<_>=cold.keys().filter(|f|cold.get(*f)!=warm.get(*f)).collect();
        let dbdiff:Vec<_>=shared.keys().filter(|f|cold.get(*f)!=shared.get(*f)).collect();
        eprintln!("LISTS {seed} {at} cold={} warm={} usable={} diff={diff:?} dbdiff={dbdiff:?} pick={:?}",cold.len(),warm.len(),shared.len(),warm.get("pick.test.mjs"));
        for (f,l) in cold {eprintln!("COLD {seed} {at} {f} {l}");}
        assert_eq!(cold,&warm,"LIST MISMATCH");assert!(dbdiff.is_empty());''')
if head:
 sub('../src/inventory/kept.rs','            made.grow(ledger, file, names)?;', '''            if std::env::var_os("LOSE_LIST").is_none(){made.grow(ledger,file,names)?;}''')
 sub('hunt/life.rs','            self.journal().poll(epoch()).unwrap();','''            let j=self.journal();
            let mut added=vec![];
            if let Some((_,Write::Kept(_,rows)))=j.engine().pending(){
                for row in rows {for &id in &row.names {
                 added.push((row.file.path.clone(),String::from_utf8(j.engine().ledger().paths().require(id).unwrap().to_vec()).unwrap()));
                }}
            }
            if matches!(j.poll(epoch()).unwrap(),journal::Progress::Committed(_)) && !added.is_empty(){
                let warm=j.review_lists();
                for (file,name) in added {eprintln!("LIVE {file} {name} {}",warm[&file]);assert!(warm[&file].contains(&name),"MISSING READER {file} {name}");}
            }''')
