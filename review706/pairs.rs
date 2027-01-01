use super::*;
use rusqlite::{Connection, params};
use std::sync::{Arc,atomic::{AtomicBool,Ordering}};
struct R(u64);
impl R {
    fn pick(&mut self, n:u64)->u64 {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 % n
    }
}
#[derive(Clone)]
struct Edit { path: PathBuf, home: String, peer: String }
impl Edit {
    fn set(&self, n:u64, tick:u64) {
        if n==0 {return;}
        let mut db=Connection::open(&self.path).unwrap();
        db.busy_timeout(Duration::from_secs(5)).unwrap();
        let t=db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).unwrap();
        let size=match n { 1=>219000,2=>65536,_=>0 };
        let who=if n==4 {&self.peer} else {&self.home};
        let list=format!("[{}\"{}.mjs\",\"x.test.mjs\",\"step{tick}\"]", "\"src/lib/nested/module.js\",".repeat(size), if tick%2==0 {"edit"} else {"skip"});
        assert_eq!(t.execute("UPDATE test_files SET closure_paths=?1,updated_by=?2 WHERE path='x.test.mjs'",params![list,who]).unwrap(),1);
        t.commit().unwrap();
    }
}
fn answer(p:&Pair,h:&Hook,reply:Reply, seed:u64, step:u64, session:&str, name:&str) {
    let Reply::Answer{answer,report,..}=reply else { panic!("expected answer") };
    let (kind,words)=match answer {
        Answer::Context(text)=>("context",text.as_str().unwrap().to_string()),
        Answer::Block(text)=>("block",text.as_str().unwrap().to_string()),
        Answer::Silent=>("silent",String::new()),
        _=>panic!("other answer")
    };
    let text=words.replace(p.f.settings.root.to_str().unwrap(),"<root>");
    println!("LINE {seed}/{step}/{session}/{name} {kind} {} {text:?}",report.is_some());
    if let Some(r)=report { vote(&p.f,&p.id,h,r,true); }
}
#[test]
#[ignore]
fn review_paired_sessions() {
    let tiny=std::env::var_os("PLANTED").is_some();
    for seed in 701..=if tiny {702} else {724} {
        let mut r=R(0xf39df15d88399dadu64 ^ seed);
        let p=Pair::with(seed%2==0);
        let root=&p.f.settings.root;
        let id=|root:&std::path::Path| squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
        let ed=Edit{ path:p.f.service.scratch.database(StoreKind::Main).unwrap(),home:id(root),peer:id(&p.peer) };
        let mut first=r.pick(2);
        for step in 0..=if tiny {0} else {8} {
            match step {
                1|4|6=>run(&p.f,&p.id,&format!("{FAIL}// red {step}")),
                3|5|7=>run(&p.f,&p.id,&format!("{PASS}// green {step}")),
                2=>p.edit("edit.mjs","export const edited = 1;"),
                _=>(),
            }
            p.settled(root,&p.id);
            let moment=r.pick(4);
            let publish=|| {p.publish(1000+(seed*10+step) as usize);p.settled(&p.peer,&p.peer_id);};
            if step>0 && moment==0 {publish();}
            if step==0 {ed.set(1,0);}
            if r.pick(2)==0 {first=1-first;}
            for i in 0..2 {
                let session=if first==i {"one"} else {"two"};
                let k=r.pick(4);
                let (name,now,g)=if step==0 {
                    let source=Some(squeal_json::JsString::from("startup"));
                    let opened=disposition_in(&p.f,Harness::ClaudeCode,(session,"main"),Origin::Start{source:source.clone()}).unwrap();
                    let LifecycleReply::Opened(g)=opened else {panic!("not opened")};
                    ("start",Event::Start{source},Some(g))
                } else if step==8 || k==0 { ("tool",Event::PostToolBatch{edited:false},None) }
                else if k==1 {("edit",Event::PostToolBatch{edited:true},None)}
                else if k==2 {("prompt",Event::Prompt{interactive:true},None)}
                else {("stop",Event::Stop{active:false,guarded:false},None)};
                let mut h=event(Harness::ClaudeCode,"main",g,now);h.session=session.into();
                let tick=10*step+2*i;
                let n=if step==0 {0} else {r.pick(5)};
                let mid=if step==0 {1} else {r.pick(5)};
                ed.set(n,tick);
                let reached=Arc::new(AtomicBool::new(false));
                let here=reached.clone();let db=ed.clone();
                BEFORE_CONFIRM.set(Some(Box::new(move||{ db.set(mid,tick+1);here.store(true,Ordering::SeqCst); })));
                let reply=p.here(&h);
                BEFORE_CONFIRM.take();
                println!("TRACE {seed}/{step}/{session}/{name} {moment} {n} {mid} {}",reached.load(Ordering::SeqCst));
                let reply=reply.unwrap_or_else(|e|panic!("seed={seed} step={step} side={i} {name} {e:?}"));
                if step>0 && moment==i+1 {publish();}
                answer(&p,&h,reply,seed,step,session,name);
            }
            if step>0 && moment==3 {publish();}
        }
    }
}
