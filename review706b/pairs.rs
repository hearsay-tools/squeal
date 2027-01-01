use super::*;
use std::cell::Cell;
const POST:Event=Event::PostToolBatch{edited:false};
const EDIT:Event=Event::PostToolBatch{edited:true};
const PROMPT:Event=Event::Prompt{interactive:true};
const STOP:Event=Event::Stop{active:false,guarded:false};
const KSTOP:Event=Event::SubagentStop{active:false,fork:false};
struct Trial { p:Pair, seed:u64, seq:Cell<usize>, next:Cell<u64> }
impl Trial {
    fn pick(&self,n:u64)->u64 {
        let x=self.next.get().wrapping_mul(2862933555777941757).wrapping_add(3037000493);
        self.next.set(x); (x>>27)%n
    }
    fn publish(&self,which:&str) {
        println!("PUBLISH {}/{} {which}",self.seed,self.seq.get());
        self.p.publish(100*self.seed as usize+self.seq.get());
        self.p.settled(&self.p.peer,&self.p.peer_id);
    }
    fn send(&self,s:&str,a:&str,label:&str,g:Option<Generation>,now:Event,mid:bool)->String {
        let mut h=event(Harness::ClaudeCode,a,g,now);
        h.session=s.into();
        let i=self.seq.get();self.seq.set(i+1);
        let id=format!("{}/{i}/{s}/{a}/{label}",self.seed);
        let by=Instant::now()+BUDGET;
        let reply=loop {
            let raw=self.p.f.service.dispatch(Request::Hook{registration:self.p.id.clone(),root:self.p.f.settings.root.clone(),hook:h.clone()}, by)
                .unwrap_or_else(|e|panic!("{id} {e:?}"));
            match Reply::decode(&raw).unwrap() {
                Reply::Pending{wait,retry_ms}=>{
                    assert!(Instant::now()<by,"{id} pending");
                    thread::sleep(Duration::from_millis(retry_ms.into()));
                    h.action=Action::Poll(wait);
                },
                done=>break done,
            }
        };
        let Reply::Answer{generation,answer,report}=reply else {panic!("{id} not Answer")};
        let (kind,words)=match answer {
            Answer::Silent=>("silent",String::new()),
            Answer::Context(t)=>("context",t.as_str().unwrap().to_string()),
            Answer::Block(t)=>("block",t.as_str().unwrap().to_string()),
            Answer::Deny(t)=>("deny",t.as_str().unwrap().to_string()),
            Answer::Continue(t)=>("continue",t.as_str().unwrap().to_string()),
            _=>panic!("{id} unexpected answer"),
        };
        let text=words.replace(self.p.f.settings.root.to_str().unwrap(),"<root>");
        println!("SAID {id} {kind} g={} r={} {text:?}",generation.is_some(),report.is_some());
        if mid {self.publish(if report.is_some(){"before-vote"}else{"after-silent"})}
        if let Some(r)=report { vote(&self.p.f,&self.p.id,&h,r,true) }
        text
    }
    fn open(&self,s:&str,a:&str) {
        let source=(a=="main").then(||squeal_json::JsString::from("startup"));
        let o=Origin::Start{source:source.clone()};
        let LifecycleReply::Opened(g)=disposition_in(&self.p.f,Harness::ClaudeCode,(s,a),o).unwrap() else {panic!("open")};
        let e=if a=="main"{Event::Start{source}}else{Event::SubagentStart{source}};
        self.send(s,a,"start",Some(g),e,false);
    }
    fn part(&self,s:&str,vanish:bool) {
        if !vanish {
            let hook=squeal_hooks::Hook{harness:Harness::ClaudeCode,session:s.into(),agent:"main".into(),action:Lifecycle::EndSession{generation:None}};
            let r=self.p.f.service.dispatch(Request::HookLifecycle{hook,root:self.p.f.settings.root.clone()},end()).unwrap();
            assert!(matches!(LifecycleReply::decode(&r).unwrap(),LifecycleReply::Ended(_)));
        }
        let n:i64=writer::snapshot(&self.p.f.service.scratch,StoreKind::Main,|tx|tx.query_row("SELECT count(*) FROM consumers WHERE session_id=?",[s],|r|r.get(0))).unwrap();
        assert_eq!(n>0,vanish);
        println!("LEFT {}/{s} vanish={vanish} n={n}",self.seed);
    }
    fn before(&self,s:&str,a:&str,tool:&str) {
        let cwd=self.p.f.settings.root.to_str().unwrap().into();
        self.send(s,a,tool,None,Event::Before{tool:tool.into(),command:None,cwd,stays:false},false);
    }
    fn act(&self,s:&str,a:&str,name:&str,e:Event)->String {self.send(s,a,name,None,e,false)}
    fn read(&self,s:&str) {
        self.before(s,"reader","Read");
        assert!(self.act(s,"reader","tool",POST).is_empty());
    }
    fn change(&self,red:bool,id:u64) {
        let code=if red{FAIL}else{PASS};
        run(&self.p.f,&self.p.id,&format!("{code}// {id}"));
        self.p.settled(&self.p.f.settings.root,&self.p.id);
    }
    fn at_stop(&self,s:&str) {
        // Hold the real runner until the Stop reaches its first fresh look.
        let gate=self.p.file(".proceed");
        self.p.edit("x.test.mjs",&format!("import {{existsSync}} from 'node:fs'; while(!existsSync({gate:?})) await new Promise(r=>setTimeout(r,5)); {FAIL}"));
        wait(||{
            let req=Request::Status{root:self.p.f.settings.root.clone(),registration:self.p.id.clone(),files:true};
            self.p.f.service.dispatch(req,end()).unwrap()["observation"]["running"].as_bool()==Some(true)
        });
        let scratch=self.p.f.service.scratch.clone();
        let root=&self.p.f.settings.root;
        let wt=squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
        let release=gate.clone();
        BEFORE_FRESH.set(Some(Box::new(move||{
            fs::write(release,"go").unwrap();
            wait(||writer::snapshot(&scratch,StoreKind::Main,|tx|tx.prepare("SELECT 1 FROM known_states WHERE worktree_id=? AND outcome='fail'")?.exists([&wt])).unwrap());
        })));
        let got=self.act(s,"main","stop-race",STOP);
        if BEFORE_FRESH.take().is_some() {fs::write(gate,"late").unwrap();panic!("missed seam");}
        println!("ATSTOP {} regressed={}",self.seed,got.contains("PASS -> FAIL"));
        self.p.settled(root,&self.p.id);
    }
    fn play(&self) {
        let (a,b)=if self.pick(2)==0{("s","t")}else{("t","s")};
        self.open(a,"main"); self.open(b,"main");
        self.open(a,"reader"); self.open(b,"editor");
        self.act(a,"main","prompt",PROMPT); self.act(b,"main","prompt",PROMPT);
        self.read(a);
        self.act(a,"main","tool",POST);
        let m=self.pick(4);
        if m==0 {self.publish("before-edit");}
        self.before(b,"editor","Edit"); self.change(true,1);
        if m==1 {self.publish("after-edit");}
        self.read(a);
        self.send(b,"editor","edit",None,EDIT,m==2);
        if m==3 {self.publish("after-vote");}
        let early=self.pick(2)==0;
        if early { self.act(a,"reader","child-stop",KSTOP); }
        let (x,y)=if self.pick(2)==0{(a,b)}else{(b,a)};
        self.act(x,"main","tool",POST);
        self.act(x,"main","stop",STOP);
        self.act(y,"main","tool",POST);
        self.act(y,"main","tool",POST);
        if !early { self.read(a);self.act(a,"reader","child-stop",KSTOP); }
        self.before(b,"editor","Edit");self.change(false,2);
        self.act(b,"editor","edit",EDIT);self.act(b,"editor","child-stop",KSTOP);
        let m=self.pick(3);
        if m==0{self.publish("before-fix-read");}
        self.send(y,"main","stop",None,STOP,m==1);
        if m==2{self.publish("between-fix-reads");}
        self.act(x,"main","prompt",PROMPT);
        self.act(y,"main","prompt",PROMPT);
        self.act(y,"main","tool",POST);
        self.part(y,self.seed%2==0);
        self.act(x,"main","tool",POST);
        if self.seed%3==0 {self.at_stop(x)} else {
            self.before(x,"main","Edit");self.change(true,3);
            self.act(x,"main","edit",EDIT);
        }
        self.act(x,"main","tool",POST);
        self.act(x,"main","prompt",PROMPT);
        self.change(false,4);
        self.act(x,"main","stop",STOP);self.act(x,"main","tool",POST);
        self.act(x,"main","stop",STOP);
        self.part(x,false);
    }
}
#[test]
#[ignore]
fn review706b_seeded() {
    for seed in 761..=784 {
        let trial=Trial{p:Pair::with(seed%2==0),seed,seq:Cell::new(0),next:Cell::new(seed^0xdbca5411f24)};
        trial.play();
    }
}
