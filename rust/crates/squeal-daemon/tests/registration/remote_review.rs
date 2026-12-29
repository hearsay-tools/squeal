use super::*;
use squeal_json::{array, to_string};
use std::path::Path;
use std::time::Instant;

fn save(repo: &Repo) {
    crate::common::git(&repo.root, &["add", "."]);
    crate::common::git(&repo.root, &["commit", "--allow-empty", "-qm", "review seed"]);
}
fn probe_owners(repo: &Repo) -> squeal_daemon::registration::Owners {
    squeal_daemon::registration::Owners::new(repo.scratch.clone(), repo.writer.clone(),
        squeal_scheduler::capacity::Capacity::new(1.try_into().unwrap(),32.try_into().unwrap()),
        temp(repo),Duration::from_secs(30)).unwrap()
}
fn sql(repo: &Repo, query: String) {
    let mut t = repo.writer.submit(Job::new(id(repo), Priority::Edit, move |tx| tx.execute_batch(&query))).unwrap();
    wait(|| match t.poll() { None => false, Some(Completion::Committed(())) => true, x => panic!("{x:?}") });
}
fn ops(home: &Path, op: &str) -> usize {
    fs::read_to_string(home.join("operations")).unwrap_or_default().lines().filter(|l| *l == op).count()
}
fn remote(repo: &Repo, root: &Path, name: &str, fail: bool) -> Settings {
    let mut s = listing(repo, true, false);
    let old = s.home.clone();
    if name != "matrix" {
        s.home = old.join(name);
        fs::create_dir_all(s.home.join(".config/squeal")).unwrap();
        fs::copy(old.join("ssh"), s.home.join("ssh")).unwrap();
        let prior=s.env.get(std::ffi::OsStr::new("PATH")).cloned().unwrap();
        s.env.insert("PATH".into(), squeal_worktree::path_first(&s.home.join("ssh"), Some(&prior)).unwrap());
    }
    s.root = root.into();
    let provider = s.home.join("provider");
    fs::write(&provider, format!(r#"#!/bin/sh
echo "$1" >> "$HOME/operations"
if [ "$1" = acquire ]; then
 if [ '{fail}' = true ]; then exit 1; fi
 echo '{{"v":1,"id":"{name}","destination":"fake","sleepOnIdle":true}}'
fi
"#)).unwrap();
    fs::set_permissions(&provider, fs::Permissions::from_mode(0o755)).unwrap();
    let hook = |op: &str| array![provider.to_str().unwrap(), op];
    let pool = object!{"provider"=>"command","providerConfig"=>object!{
        "acquire"=>hook("acquire"),"wake"=>hook("wake"),"sleep"=>hook("sleep"),"release"=>hook("release")},
        "idleSleepMinutes"=>0.1,"maxLeases"=>1,"runners"=>"all","lanes"=>"all",
        "planning"=>"remote","environmentMode"=>"match-local","whenLost"=>"not-run","diskCheck"=>object!{"enabled"=>false}};
    let config = object!{"pools"=>object!{"guest"=>pool},"repositories"=>object!{root.to_str().unwrap()=>object!{
        "stack"=>array!["guest"],"start"=>"on-demand","whenFull"=>"wait","listWhenDormant"=>true}}};
    fs::write(s.home.join(".config/squeal/pools.json"), to_string(&config)).unwrap();
    fs::write(s.home.join("exec"), "").unwrap();
    fs::write(s.home.join("release"), "").unwrap();
    s
}

#[test]
#[ignore]
fn review_matrix() {
    let rounds = std::env::var("REVIEW_ROUNDS").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
    let base = std::env::var_os("REVIEW_BASE").is_some();
    let mut bad = vec![];
    for mode in ["lookup-only", "lookup-then-run-missing"] {
        for case in ["queued", "claimed", "manual", "mixed", "gone", "passed", "unclaimable"] {
            if std::env::var("REVIEW_CASE").is_ok_and(|only| only != case) { continue; }
            if base && !matches!(case, "queued" | "claimed") { continue; }
            for round in 0..rounds {
                let repo = Repo::live(OK, mode == "lookup-then-run-missing");
                if matches!(case, "manual" | "mixed") {
                    let config = repo.root.join("squeal.config.json");
                    let tests = if case == "manual" { "x.test.mjs" } else { "y.test.mjs" };
                    let text = fs::read_to_string(&config).unwrap().replacen('{', &format!(r#"{{"checks":[{{"name":"browser","runner":"nodeTest","tests":["{tests}"],"at":"manual"}}],"#), 1);
                    fs::write(config, text).unwrap();
                    if case == "mixed" { fs::write(repo.root.join("y.test.mjs"), OK).unwrap(); }
                }
                save(&repo);
                let owners = probe_owners(&repo);
                let first = owners.start(settings(&repo.root)).unwrap();
                wait(|| first.last().is_ok_and(|o| o.ready && !o.running));
                if mode == "lookup-then-run-missing" && case != "manual" {
                    wait(|| count(&repo) > 0);
                    wait(|| first.last().is_ok_and(|o| o.ready && !o.running));
                }
                if case == "passed" && mode == "lookup-only" {
                    first.request(vec![squeal_store::repos::TestFileRef::new("app", "x.test.mjs")], 5000, end()).unwrap();
                    wait(|| count(&repo) > 0);
                    wait(|| first.last().is_ok_and(|o| o.ready && !o.running));
                }
                assert!(!first.retire(end()).unwrap().failed);
                if case != "passed" {
                    sql(&repo, "DELETE FROM known_states; DELETE FROM results; DELETE FROM runs;".into());
                }
                let before = count(&repo);
                let phase = if case == "claimed" { "running" } else { "queued" };
                sql(&repo, format!("UPDATE test_file_keys SET pending='{phase}';"));
                if case == "gone" {
                    fs::remove_file(repo.root.join("x.test.mjs")).unwrap();
                    save(&repo);
                }
                let s = remote(&repo, &repo.root, "matrix", case == "unclaimable");
                let home = s.home.clone();
                let h = owners.start(s).unwrap();
                let expected = matches!(case, "queued" | "claimed" | "mixed" | "unclaimable");
                let until = Instant::now() + Duration::from_secs(if expected && case != "unclaimable" { 12 } else { 2 });
                while Instant::now() < until {
                    if expected && case != "unclaimable" && count(&repo) > before && ops(&home, "sleep") > 0 { break; }
                    std::thread::sleep(Duration::from_millis(20));
                }
                let acquires = ops(&home, "acquire");
                let wakes = ops(&home, "wake");
                let sleeps = ops(&home, "sleep");
                let results = count(&repo) - before;
                let current = h.status(true, end()).unwrap().detail.map(|d| d.files.iter().filter(|f| f.current).count()).unwrap_or(0);
                assert!(!h.retire(end()).unwrap().failed);
                let ok = acquires == usize::from(expected) && wakes == 0
                    && results == i64::from(expected && case != "unclaimable")
                    && (sleeps == usize::from(expected && case != "unclaimable"));
                println!("MATRIX,{mode},{case},{round},{acquires},{wakes},{results},{current},{sleeps},{ok}");
                if !ok { bad.push(format!("{mode}/{case}/{round}")); }
            }
        }
    }
    assert!(bad.is_empty(), "matrix mismatches: {bad:?}");
}

#[test]
#[ignore]
fn review_concurrent() {
    let repo = Repo::live(OK, false);
    let owners = probe_owners(&repo);
    let mut roots = vec![];
    for i in 0..10 {
        let relative = format!("../tree-{i}");
        crate::common::git(&repo.root, &["worktree", "add", "--detach", "-q", &relative]);
        let root = repo.root.parent().unwrap().join(format!("tree-{i}"));
        fs::create_dir(root.join("node_modules")).unwrap();
        fs::write(root.join("x.test.mjs"),format!("{OK}\n// unique tree {i}\n")).unwrap();
        crate::common::git(&root,&["add","."]);
        crate::common::git(&root,&["commit","-qm","unique tree inputs"]);
        let first = owners.start(settings(&root)).unwrap();
        wait(|| first.last().is_ok_and(|o| o.ready));
        assert!(!first.retire(end()).unwrap().failed);
        roots.push(root);
    }
    for i in [1, 4, 8] {
        let wid = squeal_store::layout::worktree_id_of_real_path(roots[i].to_str().unwrap());
        sql(&repo, format!("UPDATE test_file_keys SET pending='queued' WHERE worktree_id='{wid}';"));
    }
    let mut settings=vec![];
    let mut homes=vec![];
    for root in &roots {
        let mut s=listing(&repo,true,false);
        s.root=root.clone();
        let wid=squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
        let home=s.home.join(wid);
        fs::create_dir_all(&home).unwrap();
        settings.push(s); homes.push(home);
    }
    let shared=&settings[0].home;
    let provider=shared.join("provider");
    fs::write(&provider,r#"#!/bin/sh
+echo "$1" >> "$HOME/$SQUEAL_WORKTREE_ID/operations"
+if [ "$1" = acquire ]; then printf '{"v":1,"id":"%s","destination":"fake","sleepOnIdle":true}\n' "$SQUEAL_WORKTREE_ID"; fi
+"#.replace("\n+","\n")).unwrap();
    fs::set_permissions(&provider,fs::Permissions::from_mode(0o755)).unwrap();
    let hook=|op:&str|array![provider.to_str().unwrap(),op];
    let pool=object!{"provider"=>"command","providerConfig"=>object!{
        "acquire"=>hook("acquire"),"wake"=>hook("wake"),"sleep"=>hook("sleep"),"release"=>hook("release")},
        "idleSleepMinutes"=>0.1,"maxLeases"=>10,"runners"=>"all","lanes"=>"all",
        "planning"=>"remote","environmentMode"=>"match-local","whenLost"=>"not-run","diskCheck"=>object!{"enabled"=>false}};
    // Remote configuration belongs to the clone root, including its linked worktrees.
    let config=object!{"pools"=>object!{"guest"=>pool},"repositories"=>object!{repo.root.to_str().unwrap()=>object!{
        "stack"=>array!["guest"],"start"=>"on-demand","whenFull"=>"wait","listWhenDormant"=>true}}};
    fs::write(shared.join(".config/squeal/pools.json"),to_string(&config)).unwrap();
    fs::write(shared.join("exec"),"").unwrap();
    fs::write(shared.join("release"),"").unwrap();
    for s in &settings {
        let env=squeal_worktree::WorktreeEnv::new(s.root.clone(),s.home.clone(),s.home.clone(),s.git.clone(),Some(s.node.clone()),s.env.clone()).unwrap();
        let remote=squeal_remote::settings::load_remote_settings(&env);
        assert!(remote.stack_for(&repo.root,&repo.root.join(".git")).is_some(),"configuration failed: {:?}",remote.problems);
    }
    let handles = settings.iter().map(|s| owners.start(s.clone()).unwrap()).collect::<Vec<_>>();
    let until=Instant::now()+Duration::from_secs(45);
    while Instant::now()<until && !settings.iter().enumerate().all(|(i,s)| ![1,4,8].contains(&i) || ops(&homes[i],"sleep")>0) {
        std::thread::sleep(Duration::from_millis(100));
    }
    for (i,s) in settings.iter().enumerate() {
        let wid=squeal_store::layout::worktree_id_of_real_path(roots[i].to_str().unwrap());
        println!("CONCURRENT-DIAG,{i},acquire={},wake={},sleep={},summary={:?}",ops(&homes[i],"acquire"),ops(&homes[i],"wake"),ops(&homes[i],"sleep"),read(&repo,&format!("remote-summary:{wid}")));
    }
    let mut n = 0;
    for (i,(h,s)) in handles.iter().zip(&settings).enumerate() {
        let a = ops(&homes[i],"acquire");
        let sleep = ops(&homes[i],"sleep");
        let wid = squeal_store::layout::worktree_id_of_real_path(roots[i].to_str().unwrap());
        let runs: i64 = repo.read(|tx|tx.query_row("SELECT count(*) FROM runs WHERE worktree_id=?", [&wid], |r|r.get(0)));
        println!("CONCURRENT,{i},{a},{runs},{sleep}");
        assert_eq!((a,runs,sleep), if [1,4,8].contains(&i) {(1,1,1)} else {(0,0,0)});
        n += a;
        assert!(!h.retire(end()).unwrap().failed);
    }
    assert_eq!(n,3);
}
