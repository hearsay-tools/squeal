from pathlib import Path
repo=Path('rust/crates/squeal-daemon')
p=repo/'tests/common/engine/journal.rs'
p.write_text(p.read_text().replace('_writers: Writers','pub writers: Writers').replace('_writers: writers','writers').replace('self._writers','self.writers'))
p=repo/'tests/hunt/mod.rs'
s=p.read_text().replace('let Ok(mut ticket) = self.repo.writer.submit(job)', 'let Ok(mut ticket) = self.repo.writer.submit(job.declared(crate::writer::Effect::no_result))')
s=s.replace('Key::new(&of, "s", "main")','Key::new(&of, &of, "main")')
s=s.replace('    fn step(&mut self, step:', '''    fn session(&mut self, at: usize) {
        use crate::{receipts::{Authority,Route},settlement::{Held,Action,Bundle},lifecycle};
        use squeal_hooks::{Hook, Lifecycle, stop::Idle};
        let c = self.agents[at].clone();
        let root = self.root(at);
        let book = Authority::<Held, ()>::new(Route{server:"a".repeat(32),registration:"b".repeat(32),root:root.to_str().unwrap().into()},&self.repo.writers);
        let end = || Instant::now()+Duration::from_secs(10);
        let mut pin = book.enroll(Hook{harness:Harness::ClaudeCode,session:self.trees[at].id.clone().into(),agent:"main".into(),action:c.generation().clone()}).unwrap();
        for action in [Action::Prompt,Action::End{idle:Idle::default(),at_revision:None}]{
            pin=book.immediate(&pin,&c,action,end(),|_| Ok(true)).unwrap();
        }
        let bundle=self.repo.read(|tx| Bundle::new(&c).heard(tx,true));
        let vote=book.offer(book.reserve(&pin,end()).unwrap(),bundle).unwrap();
        book.verdict(&pin,&vote,true,105,end()).unwrap().unwrap();
        let owner=lifecycle::Owner::new(&self.repo.scratch,&self.repo.writers,crate::context::forget);
        let hook=Hook{harness:Harness::ClaudeCode,session:self.trees[at].id.clone().into(),agent:"main".into(),action:Lifecycle::EndSession{generation:Some(c.generation().clone())}};
        assert_eq!(owner.end(&root,&hook,110,&mut lifecycle::Offline,end()).unwrap().len(),1);
        self.agents[at]=self.agent(&self.trees[at].id);
        self.count("peer session cycles");
    }
    fn step(&mut self, step:''')
s=s.replace('        self.now = step.name;', '''        self.session(1-at);
        self.news("after sibling session");
        self.now = step.name;''')
s=s.replace('        let did = (step.run)(self, at, r);','''        let did = (step.run)(self, at, r);
        assert_eq!(world::plain(&self.root(at)),world::truth(&self.root(at)),"plain after {did}");
        self.count("plain steps");''')
s=s.replace('    let mut first = steps.clone();','''    if let Ok(mode) = std::env::var("PLANTED") {
        h.session(1);
        let id=h.trees[0].id.clone();
        let lie=Job::journal(id.clone(), Priority::Edit, move |tx, verified| {
            assert!(verified,"fault requires an established proof");
            tx.execute("INSERT OR REPLACE INTO meta VALUES('fake-session','stop')",[])?;
            let n=tx.execute("UPDATE known_states SET outcome='fail' WHERE worktree_id=? AND validity='current' AND check_id IN (SELECT id FROM checks WHERE test_path='p1.test.mjs' AND kind='test')",[&id])?;
            assert_eq!(n,1);
            Ok(((),crate::writer::Effect::NoObservations))
        });
        let result=crate::journal::queue::Request::new(lie).wait(&h.repo.writer);
        if mode=="guard" {
            assert!(result.unwrap_err().to_string().contains("writer job panicked"));
            h.check(0,"rolled back",true);
            eprintln!("REFUSED AND ROLLED BACK");
            return;
        }
        result.unwrap();
        h.check(0,"planted",true);
        panic!("hunt missed it");
    }
    let mut first = steps.clone();''')
p.write_text(s)
p=repo/'tests/hunt/world.rs'
p.write_text(p.read_text().replace('"run", "--reporter=json"','"run", "--reporter=json", "--no-isolate", "--maxWorkers=1"'))
p=repo/'src/writer/transaction.rs'
if (repo/'src/writer/transaction/proof.rs').exists():
 p.write_text(p.read_text().replace('proof::after(&tx, markers, &job.root, &effect)?;', 'if std::env::var("PLANTED").as_deref()!=Ok("oracle") {proof::after(&tx, markers, &job.root, &effect)?;}'))
