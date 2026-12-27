mod review_proof {
use super::*;
use squeal_json::{array,object};
use squeal_remote::{disk_check::probe_disk,disk_recheck::DiskDecision};

fn managed(env: &WorktreeEnv) {
    let acquire=env.home().join("allocate.py");
    fs::write(&acquire,r#"import json,os,pathlib
h=pathlib.Path(os.environ['HOME']);p=h/'allocated';n=int(p.read_text())+1 if p.exists() else 1;p.write_text(str(n));cache=h/('cache-'+str(n));cache.mkdir(exist_ok=True)
print(json.dumps(dict(v=1,id=str(n),destination='box',sleepOnIdle=True,node='node',cache=str(cache))))
"#).unwrap();
    let release=env.home().join("remove.py");
    fs::write(&release,r#"import os,pathlib,shutil
h=pathlib.Path(os.environ['HOME']);id=os.environ['SQUEAL_MACHINE_ID'];shutil.rmtree(h/('cache-'+id),ignore_errors=False)
with (h/'removed').open('a') as f:f.write(id+'\n')
"#).unwrap();
    let entry=object!{"provider"=>"command","providerConfig"=>object!{
        "acquire"=>array!["python3",acquire.to_str().unwrap()],
        "release"=>array!["python3",release.to_str().unwrap()]},
        "diskCheck"=>object!{"onSlowDisk"=>"refuse"},
        "runners"=>"all","planning"=>"remote","whenLost"=>"not-run",
        "environmentMode"=>"remote-key","start"=>"on-demand"};
    settings(env,&entry.to_string(),"");
}

#[test]
fn review_real_replacement_during_connect() {
    let rounds=std::env::var("REVIEW_ROUNDS").unwrap().parse::<usize>().unwrap();
    let mut broken=0;
    for round in 0..rounds {
        let d=tempfile::tempdir().unwrap();let env=setup(d.path());managed(&env);
        let mut o=daemon(&env);
        let machine=Arc::new(Mutex::new(None::<Arc<squeal_remote::machine_share::SharedMachine>>));
        let starts=Arc::new(AtomicUsize::new(0));let start=o.start_host.clone();
        let late=machine.clone();let count=starts.clone();let log=env.home().join("replacement");
        o.start_host=Arc::new(move |mut opts| {
            count.fetch_add(1,SeqCst);
            if let Some(m)=late.lock().unwrap().take() {
                let check=opts.disk_check.take().unwrap();let log=log.clone();
                opts.disk_check=Some(Box::new(move || {
                    let old=m.current().unwrap().id;
                    m.lost()?;let refreshed=m.reach_machine()?;
                    let decision=m.check_disk(refreshed.incarnation,||Ok(DiskProbe{median_ms:100.,samples_ms:vec![100.]}))?;
                    if !matches!(decision,DiskDecision::FreshMachine{..}) {return Err(format!("no real replacement: {decision:?}").into());}
                    let new=m.reach_machine()?.id;
                    fs::write(log,format!("{old}\n{new}\n")).unwrap();
                    check()
                }));
            }
            start(opts)
        });
        let remote=create_daemon_remote(o).unwrap().unwrap();
        let (one,two)=(remote.wrap(spec()),remote.wrap(spec()));remote.wake();one.plan(Method::TestFiles,vec![]).unwrap();
        let (listed,_)=one.lane().unwrap().listed_machine().unwrap();*machine.lock().unwrap()=listed.upgrade();
        let report=two.run(&[file()],&request(&env,"replacement"));
        let raw=format!("{report:?}");let ids=fs::read_to_string(env.home().join("replacement")).unwrap_or_default();
        let allocated=fs::read_to_string(env.home().join("allocated")).unwrap();let removed=fs::read_to_string(env.home().join("removed")).unwrap_or_default();
        let right=report.as_ref().is_ok_and(|r|r["remote"]=="cmd:2"&&r["completedFiles"]==array![file()]);
        println!("REVIEW_ROW={}",object!{"case"=>"replacement","round"=>round as i64,"report"=>raw,"identities"=>ids,"allocated"=>allocated.clone(),"removed"=>removed,"starts"=>starts.load(SeqCst) as i64,"right"=>right});
        broken+=usize::from(!right||allocated!="2"||starts.load(SeqCst)!=3);
        remote.close_with(||one.close().and(two.close())).unwrap();remote.release().unwrap();
    }
    assert_eq!(broken,0,"{broken} replacement rows failed");
}

#[test]
fn review_actual_enospc_probe() {
    let d=tempfile::tempdir().unwrap();let env=setup(d.path());settings(&env,BOX,"");
    let mut o=daemon(&env);let full=std::env::var("REVIEW_FULL_DISK").unwrap();
    let errors=Arc::new(Mutex::new(Vec::new()));let out=errors.clone();
    o.probe=Arc::new(move |l| {
        let places=squeal_remote::provider::RemotePlaces{cache:full.clone(),..l.places.clone()};
        let result=probe_disk(&l.env,&l.target,&places,squeal_remote::ssh::RunOptions::new(l.deadlines.ssh_ms));
        out.lock().unwrap().push(format!("{result:?}"));result
    });
    let count=Arc::new(AtomicUsize::new(0));let n=count.clone();let start=o.start_host.clone();
    o.start_host=Arc::new(move|opts|{n.fetch_add(1,SeqCst);start(opts)});
    let remote=create_daemon_remote(o).unwrap().unwrap();let runner=remote.wrap(spec());remote.wake();
    let report=runner.run(&[file()],&request(&env,"full-disk"));let raw=format!("{report:?}");
    let errors=errors.lock().unwrap().clone();let measured=errors.iter().any(|e|e.contains("ENOSPC"));
    println!("REVIEW_ROW={}",object!{"case"=>"enospc","report"=>raw,"probe"=>errors,"enospc"=>measured,"starts"=>count.load(SeqCst) as i64});
    remote.close_with(||runner.close()).unwrap();remote.release().unwrap();
    assert!(measured);assert_eq!(count.load(SeqCst),1);
}
}

mod review_full_cache {
use super::*;
use squeal_json::{array,object};
#[test]
fn review_full_machine_cache_never_runs() {
    let d=tempfile::tempdir().unwrap();let env=setup(d.path());
    let full=std::env::var("REVIEW_FULL_DISK").unwrap();
    let entry=object!{"provider"=>"ssh","providerConfig"=>object!{"target"=>"box","node"=>"node","cache"=>full},"runners"=>"all","planning"=>"remote","whenLost"=>"not-run","environmentMode"=>"remote-key","start"=>"on-demand"};
    settings(&env,&entry.to_string(),"");
    let remote=create_daemon_remote(daemon(&env)).unwrap().unwrap();
    let runner=remote.wrap(spec());remote.wake();
    let report=runner.run(&[file()],&request(&env,"full-cache"));
    let made=env.home().join("made").exists();
    let completed=report.as_ref().is_ok_and(|r|r["completedFiles"]==array![file()]);
    println!("REVIEW_ROW={}",object!{"case"=>"full-cache","report"=>format!("{report:?}"),"made"=>made,"completed"=>completed});
    remote.close_with(||runner.close()).unwrap();remote.release().unwrap();
    assert!(!made&&!completed,"a genuinely full cache executed a file");
}
}
