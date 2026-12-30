#[test]
#[ignore]
fn review1240() {
    use std::collections::{BTreeMap,BTreeSet};
    let seed: usize = std::env::var("SEED").unwrap().parse().unwrap();
    let mut state = seed as u32;
    let mut random = |n:usize| {state=state.wrapping_mul(1664525).wrapping_add(1013904223); (state as usize>>8)%n};
    let over = if seed%2==0 {3} else {99};
    let t = Scratch::new("r");
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    let path = |n| format!("w{n}.test.mjs");
    let src = |n| format!("w{n}.mjs");
    let text = |n,k| format!("import './w{n}.mjs'; //{k}");
    let mut files = BTreeMap::new();
    for i in 0..10usize {
        let dep = if i<4 {i} else if i<6 {0} else {random(4)};
        files.insert(i,dep); t.write(&path(i),&text(dep,0usize));
    }
    for i in 0..4usize {t.write(&src(i),"export default 0;");}
    let start = || {
        let mut reg=t.reg(); reg.whole_listing=over;
        let peer=object!{"review"=>true,"imports"=>true,"trace"=>true,"files"=>array![]};
        let e=configured(&t,lane("box","not-run"),peer,None,reg);
        e.wake_remote(true).unwrap(); e
    };
    let calls=||fs::read_to_string(t.0.join("calls")).unwrap_or_default();
    let gate=t.0.join("hold-closure");
    fs::write(&gate,"").unwrap();
    let mut e=start();
    let mut edits=vec![];
    let mut held=0;
    for step in 0..6usize {
        until(|| {
            assert!(pump(&mut e,0).is_none());
            assert!(!e.control().ready && e.control().problem.is_none(),"{:?}",e.status());
            calls().matches("held closure").count()>held
        });
        std::thread::sleep(Duration::from_millis(45));
        let new=calls().matches("held closure").count();
        let before=calls().matches("there closure").count();
        fs::remove_file(&gate).unwrap();
        until(||calls().matches("there closure").count()>=before+new-held);
        std::thread::sleep(Duration::from_millis(150));
        println!("GATE seed={seed} step={step} released={} over={over}",new-held);
        held=new;
        if step<5 {fs::write(&gate,"").unwrap();}
        let n=4+random(6);
        let d=random(4);
        match step {
            0|1 => {t.write(&src(0),&format!("export default {};",step+seed)); edits.push(format!("src0={}",step+seed));},
            2 => {let d=(files[&n]+1+random(3))%4; t.write(&path(n),&text(d,step));files.insert(n,d);edits.push(format!("rewire{n}:{d}"));},
            3 => {let i=10+random(8);t.write(&path(i),&text(d,step));files.insert(i,d);edits.push(format!("add{i}:{d}"));},
            4 => {fs::remove_file(t.0.join("repo").join(path(n))).unwrap();files.remove(&n);edits.push(format!("delete{n}"));},
            _ => {let x=random(4);t.write(&src(x),&format!("export default {};",step+seed)); edits.push(format!("src{x}={}",step+seed));}
        }
        e.reconcile();
    }
    type Keys=BTreeMap<String,String>;
    let settle=|e:&mut WorktreeEngine,base:u64| {
        let mut ran=Keys::new(); let mut partial=false; let start=Instant::now();
        until_in(24,|| {
            if let Some(b)=pump(e,base+start.elapsed().as_millis() as u64) {
                for f in b.files {assert_eq!(f.decision,Decision::Accepted);ran.insert(f.file.path,f.key);}
            }
            if e.partial_inventory() {partial=true;assert!(!e.control().ready);}
            let s=e.status();assert!(s.problem.is_none(),"{s:?}");
            s.ready && !s.running && s.files.len()==files.len() && s.files.iter().all(|f| f.current)
        });
        let keys=e.status().files.into_iter().map(|f|(f.file.path,f.key)).collect::<Keys>();
        (keys,ran,partial)
    };
    let (keys,ran,partial)=settle(&mut e,100);
    let target=random(4);
    t.write(&src(target),&format!("export default {};",seed+60));
    e.reconcile();
    let rev=e.status().revision;
    until(||{assert!(pump(&mut e,30_000).is_none());e.status().revision>rev});
    let (finals,reran,_)=settle(&mut e,30_000);
    e.shutdown().unwrap();
    let mut clean=start();
    let (fresh,again,_)=settle(&mut clean,0);
    clean.shutdown().unwrap();
    let want: BTreeSet<_>=files.iter().filter(|(_,d)| **d==target).map(|(&n,_)|path(n)).collect();
    let delta: Keys=fresh.iter().filter(|(p,_)|want.contains(*p)).map(|(p,k)|(p.clone(),k.clone())).collect();
    let equal=|a:&Keys,b:&Keys|a==b;
    let mut bad=finals.clone();bad.get_mut(&path(0)).unwrap().push('!');
    let detected=!equal(&bad,&fresh);
    println!("ROW seed={seed} over={over} edits={edits:?} partial={partial} target={target} expected={want:?} reran={:?} accepted={:?} fresh={:?} fault={detected}",reran.keys(),ran.keys(),again.keys());
    for (p,key) in &fresh {println!("KEY seed={seed} {p} live={} fresh={key}",finals.get(p).map(String::as_str).unwrap_or("ABSENT"));}
    println!("CHECK seed={seed} initial={} expected_runs={} keys={} fresh_runs={} fault={detected}",equal(&keys,&ran),equal(&delta,&reran),equal(&finals,&fresh),equal(&fresh,&again));
    assert!(equal(&finals,&fresh) && equal(&keys,&ran) && equal(&fresh,&again) && equal(&delta,&reran) && detected);
}
