use super::*;
use crate::revision::{self, Disk, Candidate, Trigger};
use std::path::Path;

fn file(project:&str,name:&str,inputs:&[&str])->Closure {
    Closure { test_file:TestFileRef::new(project,name),paths:inputs.iter().copied().map(Arc::from).collect(),imports:None,packages:None,globs:None,own_walk:true }
}
fn look(listing:&mut Listing, ledger:&mut Ledger, watch:&mut Watch)->io::Result<()> {
    let pass=listing.stage(ledger,watch,&Batch{paths:vec![],lost:None,reconcile:true},100,1000)?;
    listing.accept(ledger,pass)?; Ok(())
}
fn directed(which:&str)->io::Result<()> {
 fixture(which, |root, listing, ledger, watch,read| {
    let mut keys=Keying::default();
    let mut prev=None;
    for path in ["u","v","x","z"] { fs::write(root.join(path),"A")?; }
    let mut hist=vec![];
    for step in 0..5 {
        let event=step==1;
        let which_now=if event {which} else {"ordinary"};
        let text=if step==0 || step==3 {"A"} else {"B"};
        fs::write(root.join("x"),text)?;
        let mut envs=read.environments.to_vec();
        if which_now=="common" {envs[0].runner.runner_version="4".into();}
        let mut owners=read.producers.to_vec();
        let mut rows=vec![file("app","t",&["x","./x"]),file("app","u",&["x","z"])];
        if which=="two_projects" || which=="project_gone" && !event {
            let mut env=envs[0].clone();env.runner.project="project2".into();envs.push(env);
            owners.push(("project2".into(),owners[0].1.clone()));
            rows.push(file("project2","t",&["x"]));
            if which_now=="two_projects" {envs[1].runner.runner_version="4".into();}
        }
        let mut whole=true;
        match which_now {
           "skip"=>rows.truncate(1),
           "first"=>{whole=false;rows.truncate(1);},
           "error"=>rows.insert(1,file("app","t",&["x"])),
           "glob"=>rows[1].globs=Some(vec![]),
           "git"=>rows[1].paths.push(".git".into()),
           "withdraw"=>{keys.invalidate();rows[0].paths.push("earlier".into());},
           "names"=>{let old=keys.names.find("x").unwrap();for i in 0..130 {keys.names.add(&format!("a{i}"))?;}keys.names.rank();assert_eq!(keys.names.find("x"),Some(old));rows[0].paths.push("aaa".into());},
           _=>(),
        }
        let read=Observation{policy:read.policy,producers:&owners,environments:&envs,closures:&rows};
        let mut get=|k:&mut Keying|->io::Result<_>{
           let mut other=Others::new();
           if which_now=="remote" {let core=Identity::container("v26.13.0","linux","arm64")?.core("none",vec![]);other.insert(rows[0].test_file.clone(),OtherMachine{actual:(&core).into(),key:None});}
           for _ in 0..5 {
              look(listing,ledger,watch)?;
              if let Some(mut index)=k.refresh_for(ledger,listing,&read,&mut [&mut other],whole)? {
                let values=index.rows().to_vec();
                index.release_closures();
                return Ok((values,other.remove(&rows[0].test_file).map(|v|v.key.unwrap())))
              }
              if which_now=="withdraw" {k.invalidate();return Err(io::Error::other("withdrawn before build"));}
           }
           panic!("did not settle: {which} {step}");
        };
        let w=get(&mut keys);let c=get(&mut Keying::default());
        if matches!(which_now,"error"|"withdraw") {
           for e in [w.unwrap_err(),c.unwrap_err()] {assert_eq!(e.to_string(),if which_now=="error" {"duplicate test closure"} else {"withdrawn before build"});}
           assert_eq!(keys.memo.review_count(),if which_now=="error" {1} else {2});
        } else {
           let w=w?;assert_eq!(w,c?,"{which} {step}");
           let expected=match which_now {"skip"|"glob"|"git"=>1,"remote"=>0,"first"=>2,_=>rows.len()};
           assert_eq!(keys.memo.review_count(),expected,"{which} {step}");
           if step==2 && !matches!(which,"common"|"two_projects") {assert_eq!(keys.memo.hits,match which {"skip"|"glob"|"git"|"names"=>1,"project_gone"|"same_name"=>2,_=>0},"{which}");}
           if step==4 {assert_eq!(keys.memo.hits,0);}
           if which=="same_name" {assert_ne!(prev.replace(w.0[0].1.key.clone())==Some(w.0[0].1.key.clone()),step!=2);}
        }
        hist.push((keys.memo.review_count(),keys.memo.hits));
    }
    println!("DIRECT {which} (retained,hits)={hist:?}"); Ok(())
 })
}
macro_rules! cases {($($case:ident),*)=>{$(#[test] fn $case()->io::Result<()>{directed(stringify!($case))})*};}
cases!(skip,first,error,withdraw,project_gone,common,two_projects,remote,git,glob,names,same_name);

fn stage(root:&Path, ledger:&mut Ledger, keys:&Keying)->io::Result<()> {
    let mut candidates=keys.exact_inputs().map(Candidate::file).collect::<Vec<_>>();
    for p in ["t","u","x","y","z"] {candidates.push(Candidate::file(ledger.intern(p.as_bytes())?));}
    let mut disk=Disk::new(root,squeal_keys::files::ObjectFormat::Sha1,||1000)?;
    let pass=ledger.stage(&mut disk,revision::Batch{trigger:Trigger::Watch,created_at:1,head:ledger.head().unwrap().clone(),candidates})?;
    ledger.accept(pass)
}
fn fast(keys:&mut Keying,root:&Path,listing:&mut Listing,ledger:&mut Ledger,read:&Observation<'_>,whole:bool)->io::Result<Index>{
    for _ in 0..4 {
        if let Some(idx)=keys.refresh_for(ledger,listing,read,&mut [],whole)? {return Ok(idx);}
        stage(root,ledger,keys)?;
    }
    panic!("registration did not settle")
}
#[test]
fn histories()->io::Result<()> {
 fixture("random1247",|root,listing,ledger,watch,read|{
    fs::write(root.join("u"),"test")?;
    look(listing,ledger,watch)?;
    for seed in [11u64,817,1977,3981,83091,987601,744131,4194311] {
        let mut state=seed;
        let mut next=|n:usize| {state^=state<<13;state^=state>>7;state^=state<<17;(state>>8) as usize%n};
        let (mut counts,mut edits,mut hits,mut compared)=([0;3],[0;8],0,0);
        for seq in 0..256 {
            let mut keys=Keying::default();
            let mut value=[1,2,1];let mut cfg=false;let mut more=[false,true];
            let mut trace=vec![];
            for i in 0..10 {
                let (p,j)=(next(3),next(2));
                let edit=if i==0 {7}else{next(8)};
                match edit {
                    0=>value[p]=2+next(3),1=>value[p]=1,2=>value[p]=0,3=>value[p]=1+next(4),4=>value.swap(p,(p+1)%3),
                    5=>cfg=!cfg,6=>more[j]=!more[j],_=>(),
                }
                edits[edit]+=1;
                for (path,v) in ["x","y","z"].into_iter().zip(value){let name=root.join(path);
                    if v!=0 {fs::write(name,"abcd".repeat(v))?;} else if name.exists() {fs::remove_file(name)?;}
                }
                let kind=if i==0 || i==9 {0} else {next(5).min(2)};
                let kind=match kind {0=>0,1=>1,_ if next(3)==0=>2,_=>0};
                counts[kind]+=1;
                let mut env=read.environments[0].clone(); if cfg {env.runner.runner_version="4".into();}
                let mut rows=vec![file("app","t",&["x"]),file("app","u",&["x","y"])];
                for (r,add) in rows.iter_mut().zip(more) {if add {r.paths.push("z".into());}}
                if next(2)==1 {rows.reverse();}
                if kind==1 {rows.truncate(1);}
                if kind==2 {let f=rows[0].test_file.path.clone();rows.insert(1,file("app",&f,&["x"]));}
                let read=Observation{environments:&[env],closures:&rows,..read};
                stage(root,ledger,&keys)?;
                trace.push((edit,value,cfg,more,kind,rows[0].test_file.path.clone()));
                let warm=fast(&mut keys,root,listing,ledger,&read,kind!=1);
                let cold=fast(&mut Keying::default(),root,listing,ledger,&read,kind!=1);
                if kind==2 {
                    for r in [warm,cold] {assert_eq!(r.err().unwrap().to_string(),"duplicate test closure");}
                    continue;
                }
                let (warm,cold)=(warm?,cold?);
                if kind==0 {hits+=keys.memo.hits;}
                for row in &rows {
                    let test=&row.test_file;
                    let a=warm.get(ledger,test).unwrap();let b=cold.get(ledger,test).unwrap();
                    compared+=1;
                    assert_eq!(a.key,b.key,"STALE1247 seed={seed} seq={seq} step={i} test={test:?} trace={trace:?}");
                    assert_eq!(a,b,"other fields seed={seed} seq={seq} step={i}");
                }
            }
        }
        println!("RANDOM seed={seed} sequences=256 whole-prefix-error={counts:?} edits={edits:?} comparisons={compared} whole_hits={hits}");
        assert!(hits>0 && counts.iter().all(|n|*n>0));
    }
    Ok(())
 })
}
