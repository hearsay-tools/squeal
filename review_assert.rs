#[test]
#[ignore]
fn review_writer_created_present() { review_runtime(true, true) }
#[test]
#[ignore]
fn review_writer_excluded_present() { review_runtime(false, true) }
#[test]
#[ignore]
fn review_writer_created_absent() { review_runtime(true, false) }
fn review_runtime(created:bool, exists:bool) {
    {
        let t=Scratch::new("writer");
        let config=r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"runtimeFiles":[{"project":"app","tests":["a.test.mjs"],"paths":["made"],"createdByRun":CREATED}],"coverage":{"enabled":false}}"#;
        t.write("squeal.config.json",&config.replace("CREATED",&created.to_string()));
        t.write("a.test.mjs",r#"import test from 'node:test';import n from './n.mjs';import fs from 'node:fs';
test('review_output',async()=>{fs.appendFileSync('../starts','x');fs.writeFileSync('made',String(Date.now()));await new Promise(r=>setTimeout(r,1100));throw Error('wrong')});"#);
        if exists {t.write("made","ready");}
        for i in 0..7 { t.write(&format!("other{i}.test.mjs"),"import test from 'node:test';test('other',()=>{});"); }
        let mut reg=t.reg();reg.whole_listing=3;reg.long_listing=0;
        let mut e=WorktreeEngine::start(reg,Seed::default(),0).unwrap();
        let mut log=first_part::Log::default();log.rest(&mut e);
        t.write("n.mjs","export default 2;");e.reconcile();
        let start=Instant::now();let mut entered=0;let mut results=vec![]; let mut partial=false;
        until_in(23,||{
            let now=start.elapsed().as_millis() as u64;
            if let Some(b)=pump(&mut e,now){
                assert_eq!(b.end,End::Completed);
                assert_eq!(b.files.len(),1);
                let f=&b.files[0];
                assert_eq!(f.file.path,"a.test.mjs");
                assert_eq!(f.decision,Decision::Accepted);
                assert!(f.states.iter().any(|s|s.outcome==Outcome::Fail));
                results.push(format!("{:?} {:?}",b.end,b.files.iter().map(|f| (&f.file.path,f.decision,f.states.iter().map(|s|s.outcome).collect::<Vec<_>>())).collect::<Vec<_>>()));
            }
            partial |= e.partial_inventory();
            let count=fs::read_to_string(t.0.join("starts")).unwrap_or_default().len();
            if count>entered {entered=count;e.reconcile();}
            now>14000 || entered>=8 || !results.is_empty() && e.control().ready && !e.control().running && e.status().files.iter().all(|f|f.phase!=Some(Phase::Queued))
        });
        let s=e.status();let a=s.files.iter().find(|f|f.file.path=="a.test.mjs").unwrap();
        eprintln!("REVIEW writer created={created} existed={exists} partial={partial} entered={entered} results={results:?} current={} phase={:?}",a.current,a.phase);
        assert!(partial);
        assert_eq!(entered,1);
        assert_eq!(results.len(),1);
        assert!(a.current);
        assert_eq!(a.phase,Some(Phase::Settled));
        assert!(e.control().ready && !e.control().running);
        e.shutdown().unwrap();
    }
}
