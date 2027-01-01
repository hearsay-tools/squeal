"""PROBE ONLY: say where the engine is."""
D='rust/crates/squeal-engine/src/assembly/'
def put(f,a,b):
    s=open(D+f).read(); assert s.count(a)==1,(f,a,s.count(a)); open(D+f,'w').write(s.replace(a,b))
SAY='''
pub(crate) fn say1220(line: String) {
    static LAST: std::sync::Mutex<(String, usize)> = std::sync::Mutex::new((String::new(), 0));
    let mut last = LAST.lock().unwrap();
    if last.0 != line && last.1 < 6000 { eprintln!("T1220 {line}"); last.0 = line; last.1 += 1; }
}
'''
s=open(D+'mod.rs').read(); s=s.replace("enum State {","enum State {",1).replace("#[derive(PartialEq, Eq)]\nenum State","#[derive(PartialEq, Eq, Debug, Clone, Copy)]\nenum State")+SAY; open(D+'mod.rs','w').write(s)
put('drive.rs',"        match self.state {\n            State::Dirty => {\n                let Ok(retry)","        crate::assembly::say1220(format!(\"at {} state {:?} permit {} flights {} hosts {} restart {} reconciling {} problem {:?} retry_at {}\", self.now, self.state, permit.is_ok(), self.flights.len(), self.hosts.len(), self.restart, self.reconciling, self.problem, self.retry_at > self.now).split_once(\" state\").unwrap().1.to_owned());\n        match self.state {\n            State::Dirty => {\n                let Ok(retry)")
put('writer.rs',"        self.listing.accept(&mut self.ledger, batch.pass)?;\n","        crate::assembly::say1220(format!(\"accept state {:?} changed {changed} numbered {numbered} impact {} moved {:?} touched {} first {} revealed {} lost {} epoch {:?}\", self.state, batch.impact.is_some(), batch.pass.moved().iter().take(5).collect::<Vec<_>>(), batch.pass.revision().touched().len(), batch.first, batch.revealed, batch.lost, self.ledger.epoch()));\n        self.listing.accept(&mut self.ledger, batch.pass)?;\n")

s=open(D+'drive.rs').read(); a="    fn relist_ended(&mut self) {\n"; assert s.count(a)==1; s=s.replace(a,a+"        crate::assembly::say1220(format!(\"relist_ended routed {} retry_at {}\", self.can_regrow_routed(), self.retry_at > self.now));\n"); open(D+'drive.rs','w').write(s)
