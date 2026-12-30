import sys
from pathlib import Path
base=sys.argv[1]=='base'
dir=Path('crates/squeal-daemon/tests')
repo=dir/'common/engine/journal.rs'
hunt=dir/'hunt/mod.rs'
def add(p,s):p.write_text(p.read_text()+'\n'+s)
def sub(p,old,new):
 s=p.read_text(); assert old in s, old; p.write_text(s.replace(old,new,1))
if base:
 add(repo,'''impl Repo {
    pub fn from_disk(root: PathBuf) -> Self {
        let scratch=Scratch::open(&root).unwrap();
        let writers=Writers::open(&scratch).unwrap();
        Self {writer:writers.writer(StoreKind::Main), scratch, root, _writers:writers, _tmp:tempfile::tempdir().unwrap()}
    }
}''')
 add(hunt,'''#[test]
#[ignore]
fn old_writer() {
 let root=PathBuf::from(std::env::var_os("HUNT_DISK").unwrap());
 let repo=Repo::from_disk(root.clone());
 let mut life=Life::new(&repo,&root,"previous",None);
 assert!(life.settle(world::truth(&root).len()));
 life.end();
 repo.close().unwrap();
 eprintln!("OLD WRITER DONE");
}''')
 sys.exit()
add(repo,'''impl Repo {
    pub fn between(self) -> Self {
        let Self{_writers,writer,scratch,root,_tmp}=self;
        drop(writer);
        _writers.close().unwrap();
        let ran=Command::new(std::env::var_os("PREVIOUS").unwrap())
          .args(["hunt::old_writer","--exact","--ignored","--nocapture"])
          .env("HUNT_DISK",&root).status().unwrap();
        assert!(ran.success());
        let writers=Writers::open(&scratch).unwrap();
        Self {writer:writers.writer(StoreKind::Main), scratch, root, _writers:writers, _tmp}
    }
}''')
add(Path('crates/squeal-engine/src/assembly/status.rs'),'''impl WorktreeEngine {
    pub fn review_readers(&self, path:&str) -> Vec<String> {
       let Some(id) = self.ledger.paths().lookup(path.as_bytes()) else {return Vec::new()};
       self.inventory.index.as_ref().unwrap().readers_of(&self.ledger, id).into_iter().map(|r| r.path).collect()
    }
}''')
sub(Path('crates/squeal-daemon/src/inventory/own.rs'),'std::cell::Cell::new(HOOKS_READ)','std::cell::Cell::new((0,0))')
sub(Path('crates/squeal-daemon/src/inventory/rows.rs'),'&& self.lists.of_a_peer(file)? {','&& self.lists.of_a_peer(file)? {\n            eprintln!("PEER HELD {}", file.path);')
extra=dir/'hunt/extra.rs'
add(extra,'''fn reroute(h:&mut super::Hunt,at:usize,r:&mut crate::random::Random) -> String {
 let i=1+r.below(12);
 super::world::put(&h.root(at),"p0.test.mjs",&super::world::imports(i));
 format!("p0 now reads m{i}")
}''')
extra.write_text(extra.read_text().replace('pub const STEPS: &[Step] = &[];', 'pub const STEPS: &[Step] = &[Step {name:"reroute",weight:4,run:reroute}];'))
sub(hunt, 'let keys: Keys = files.map', '''if std::env::var_os("NO_COMPARE").is_none() {
            let at=self.trees.iter().position(|t| t.root==root).unwrap();
            if self.trees[at].engine().control().ready {
               let warm=self.trees[at].engine();
               for i in 0..world::MODULES {
                   let path=format!("src/m{i}.mjs");
                   let actual=warm.review_readers(&path);
                   let fresh=life.engine().review_readers(&path);
                   if fresh!=actual {self.found(&format!("WRONG REACH {path}: {actual:?} instead of {fresh:?}"),"comparison")}
                   for t in world::truth(root).into_keys() {
                      if fs::read_to_string(root.join(&t)).unwrap().contains(&format!("'./{path}'")) && !actual.contains(&t) {
                        self.found(&format!("MISSING READER {t} of {path}"),"comparison");
                      }
                   }
                   self.counts.entry("selection checks".into()).and_modify(|n|*n+=1).or_insert(1);
               }
            }
        }
        let keys: Keys = files.map''')
sub(hunt,'let (mut expected, mut excused)', '''if whole {
            assert_eq!(cold,keys,"membership and keys, {when}, {:?}",self.log);
            let plain=world::plain(&self.root(at));
            assert_eq!(plain,truth,"plain Vitest {when}");
            self.count("plain vitest comparisons");
        }
        let (mut expected, mut excused)''')
sub(hunt,'if r.below(4) == 0 {','if false {')
sub(hunt,'        self.settle(at);','''        self.cold=None;
        assert!(self.settle(at),"unanswered {:?}",self.log);''')
sub(hunt,'        self.check(other, "in the other worktree", false);','''        assert!(self.settle(other),"unanswered peer");''')
sub(hunt,'    let mut first = steps.clone();','''    let run=|h:&mut Hunt,at:usize,name:&str,r:&mut Random| {
        let step=steps.iter().find(|step|step.name==name).unwrap();
        h.now=step.name;
        let did=(step.run)(h,at,r);
        h.log.push(format!("{} in worktree {at}: {did}",step.name));
        eprintln!("seed {} {}",h.seed,h.log.last().unwrap());
        h.trees[at].look();
        h.check(at,DIRECTLY,false);
        h.cold=None;
        assert!(h.settle(at));
        assert!(h.settle(1-at));
    };
    run(&mut h,0,"edit",&mut r);
    run(&mut h,1,"reroute",&mut r);
    run(&mut h,1,"commit",&mut r);
    run(&mut h,0,"new-file",&mut r);
    run(&mut h,1,"edit",&mut r);
    run(&mut h,0,"commit",&mut r);
    run(&mut h,1,"checkout",&mut r);
    // Normal worktree removal, then recreation at the same path.
    let gone=h.trees.pop().unwrap(); h.agents.pop();
    gone.end();
    crate::common::git(&h.root(0), &["worktree","remove","--force","../peer"]);
    h.log.push("peer removed".to_owned());
    assert!(h.settle(0));
    let peer=h.repo.linked();world::ignored(&peer);
    h.trees.push(Life::new(&h.repo,&peer,"returning",None));
    h.agents.push(h.agent(&h.trees[1].id));
    h.log.push("peer at same head again".to_owned());
    assert!(h.settle(1));assert!(h.settle(0));
    // Close all writers and engines, use the actual previous writer, restart.
    h.trees.drain(..).for_each(Life::end); h.agents.clear();
    world::put(&h.repo.root,"p3.test.mjs",&world::imports(15));
    h.repo=h.repo.between();
    let by_old:i64=h.repo.read(|tx|tx.query_row("SELECT count(*) FROM test_files WHERE path='p3.test.mjs' AND closure_paths LIKE '%src/m15.mjs%'",[],|r|r.get(0)));
    assert_eq!(by_old,1,"missing previous-writer change");
    h.log.push("previous writer changed p3, restarted".into());
    for (i,root) in [h.repo.root.clone(),peer].iter().enumerate(){
      h.trees.push(Life::new(&h.repo,root,&format!("restarted{i}"),None));
      h.agents.push(h.agent(&h.trees[i].id));
      assert!(h.settle(i));
    }
    let mut first = steps.clone();''')
