import pathlib,sys
path=pathlib.Path('crates/squeal-daemon/tests/hunt')
p=path/'life.rs';s=p.read_text().replace('    fn step(&mut self)', '    pub fn step(&mut self)');p.write_text(s)
p=path/'mod.rs';s=p.read_text();i=s.index('        self.check(at, DIRECTLY, false);');s=s[:i]+'''        if step.name=="folder" && self.log.len()==3 {
            let start=Instant::now();
            let read=|h:&Hunt| {
                let id=&h.trees[at].id;
                h.repo.read(|tx|tx.query_row("SELECT count(*) FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND c.test_path='list.test.mjs' AND s.validity='current' AND s.outcome='pass'",[id],|row|row.get::<_,i64>(0)))
            };
            let mut last=read(self);
            eprintln!("WINDOW initial old_pass={} withdrawn={} narrow={narrow:?}",last,self.withdrawn(at));
            for i in 0..4000 {
                self.trees[at].step();
                let listing=matches!(self.trees[at].engine().pending(),Some((_,squeal_engine::assembly::Write::Inventory(_)))) && !self.trees[at].engine().partial_inventory();
                self.trees[at].save();
                let count=read(self);
                if count!=last || listing {eprintln!("WINDOW tick={i} ms={} full_listing={listing} old_pass={count} withdrawn={}",start.elapsed().as_millis(),self.withdrawn(at));}
                last=count;
                if listing {break;}
                thread::sleep(Duration::from_millis(1));
            }
            let complete=self.settle(at);
            eprintln!("WINDOW settled={complete} old_pass={} ms={}",read(self),start.elapsed().as_millis());
            return;
        }
'''+s[i:];p.write_text(s)
