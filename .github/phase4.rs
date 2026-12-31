#[test]
fn review_phase(){
    use std::io::{BufRead,BufReader,Write as _};
    use std::process::Stdio;
    for phase in [16000u64, 8000, 24000] {
        let t=Scratch::new("phase");
        let mut w=Command::new("/usr/bin/python3").args(["-u","-c",r#"import mmap,sys
f=open(sys.argv[1],'r+b');m=mmap.mmap(f.fileno(),0);print('ready');input()
m[15:16]=b'2';m.flush();print('changed');input();m.close();f.close()"#]).arg(t.0.join("repo/n.mjs")).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut said=BufReader::new(w.stdout.take().unwrap()).lines();
        assert_eq!(said.next().unwrap().unwrap(),"ready");
        commit(&t);
        let e=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();
        let mut idle=Idle{t,e,now:0,ahead:1000,grants:0};
        idle.settle();idle.sleep();
        let zero=idle.now;
        let old_due=idle.e.kit_watch_due();
        idle.now+=phase;idle.run();idle.ends(&Outcome::Pass);
        let at=idle.now;
        let rev=idle.e.ledger().number();
        let due=idle.e.kit_watch_due();
        writeln!(w.stdin.as_mut().unwrap(),"edit").unwrap();
        assert_eq!(said.next().unwrap().unwrap(),"changed");
        assert_eq!(fs::read_to_string(idle.t.0.join("repo/n.mjs")).unwrap(),"export default 2;");
        let mut looks=vec![];
        let mut current_at_cap=false;
        while idle.now-at < 350000 && idle.e.ledger().number()==rev {
            let next=idle.e.kit_watch_due();
            idle.now=(idle.now+1000).min(next.max(idle.now+1));
            if idle.now>at+300000 && !current_at_cap {idle.now=at+300000;}
            if idle.settle(){looks.push(idle.now-at);}
            if idle.now==at+300000 {current_at_cap=idle.e.status().files[0].current;}
            if idle.now==at+300000 && !current_at_cap {break;}
        }
        let elapsed=idle.now-at;
        let s=idle.e.status();
        println!("PHASE offset={} before_due={} after_due={} elapsed={elapsed} current_pass_at_300s={current_at_cap} looks={looks:?} rev={rev}->{}",at-zero,old_due-zero,due-zero,s.revision);
        assert!(idle.e.ledger().number()>rev);
        idle.grants=usize::MAX;
        until(||{idle.now+=25;idle.settle();idle.e.status().files[0].current});
        idle.ends(&Outcome::Fail);
        println!("PHASE_END offset={} PASS->FAIL",at-zero);
        writeln!(w.stdin.as_mut().unwrap(),"done").unwrap();
        assert!(w.wait().unwrap().success());
        idle.e.shutdown().unwrap();
    }
}
