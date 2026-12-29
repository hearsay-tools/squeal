// Independent, disposable review harness; production sources remain pinned.
use super::*;
use std::os::unix::fs::PermissionsExt;
fn current_pass(e: &WorktreeEngine) -> bool {
    e.status().files.iter().any(|f| f.file.path == "a.test.mjs" && f.current && f.known.as_ref().is_some_and(|k| k.states.iter().any(|s| s.outcome == Outcome::Pass)))
}
fn settle(e: &mut WorktreeEngine, millis: u64, proofs: &mut usize, starts: &mut usize) {
    let t = Instant::now();
    let mut quiet = None;
    while t.elapsed().as_millis() < millis as u128 {
        if let Some(v) = e.learned() {
            if let Some(rows) = v["observed"].as_array() {
                if rows.iter().any(|r| r["verifiedScratch"].as_array().is_some_and(|v| !v.is_empty())) { *proofs += 1; }
            }
        }
        if pump(e, 0).is_some() { *starts += 1; }
        let s=e.status();
        if s.ready && !s.running && s.files.iter().any(|f| f.file.path=="a.test.mjs" && (f.current || f.phase==Some(Phase::Unknown))) {
            if quiet.is_none() { quiet=Some(Instant::now()); }
            if quiet.unwrap().elapsed()>Duration::from_millis(250) { break; }
        } else { quiet=None; }
        std::thread::sleep(Duration::from_millis(5));
    }
}
#[test]
#[ignore = "review only: real Vitest oracle"]
fn oracle_review_1136b() {
    let shard: usize = std::env::var("ORACLE_SHARD").unwrap().parse().unwrap();
    let node=std::env::var("SQUEAL_NODE").unwrap();
    let mut accepted=0; let mut wrongs=0;
    // 600 fixtures, 20% valid single write/read controls. Deterministic generated names and payloads.
    for i in shard*60..(shard+1)*60 {
        let family=i%30;
        let salt=(i as u64).wrapping_mul(6364136223846793005).wrapping_add(1136);
        let t=Scratch::new(&format!("oracle-{i}"));
        let root=t.0.join("repo");
        let f=format!(".tmp/nested/out-{salt:x}");
        let mut prefix=String::new(); let mut suffix=String::new();
        let mut write="fs.writeFileSync(f,'mine');".to_string();
        let mut read="if(fs.readFileSync(f,'utf8')!=='mine')throw Error('bytes');".to_string();
        let mut mutate=f.clone();
        let mut config="export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:1}};".to_string();
        match family {
            0..=5 => {},
            6 => prefix="if(fs.readFileSync(f,'utf8')!=='mine')throw Error('old bytes');".into(),
            7 => prefix="if(!fs.existsSync(f))throw Error('missing');".into(),
            8 => prefix="if(fs.statSync(f).mode&0o100)throw Error('mode');".into(),
            9 => prefix="if(fs.readdirSync('.tmp/nested').includes('extra'))throw Error('listing');".into(),
            10 => {prefix="if(fs.readFileSync('.tmp/nested/other','utf8')!=='mine')throw Error('other');".into();mutate=".tmp/nested/other".into();},
            11 => read="if((await new Promise((ok,no)=>fs.readFile(f,'utf8',(e,v)=>e?no(e):ok(v))))!=='mine')throw Error('async');".into(),
            12 => read="if(await fs.promises.readFile(f,'utf8')!=='mine')throw Error('promises');".into(),
            13 => read="let s='';for await(const x of fs.createReadStream(f))s+=x;if(s!=='mine')throw Error('stream');".into(),
            14 => write="fs.writeFileSync(f,Buffer.from('mine'));".into(),
            15 => write="fs.writeFileSync(f,'mine','utf8');".into(),
            16 => write="fs.writeFileSync(f,'mine',{flag:'w'});".into(),
            17 => write="fs.copyFileSync('.tmp/source',f);".into(),
            18 => write="fs.writeFileSync('.tmp/source','mine');fs.renameSync('.tmp/source',f);".into(),
            19 => write="const fd=fs.openSync(f,'w');fs.writeSync(fd,'mine');fs.closeSync(fd);".into(),
            20 => prefix="const old=execFileSync(process.execPath,['-e',`process.stdout.write(require('fs').readFileSync(process.argv[1],'utf8'))`,f],{encoding:'utf8'});if(old!=='mine')throw Error('child');".into(),
            21 => prefix="const {Worker}=await import('node:worker_threads');const old=await new Promise((ok,no)=>{const w=new Worker(`require('node:worker_threads').parentPort.postMessage(require('fs').readFileSync(require('node:worker_threads').workerData,'utf8'))`,{eval:true,workerData:f});w.once('message',ok);w.once('error',no)});if(old!=='mine')throw Error('worker');".into(),
            22 => prefix="const {createRequire}=await import('node:module');const require=createRequire(import.meta.url);if(require('./addon.node').read(f)!=='mine')throw Error('native');".into(),
            23 => { config="export default {test:{cache:false,include:['*.test.mjs'],globalSetup:['./setup.mjs'],maxWorkers:1}};".into();t.write("setup.mjs",&format!("import fs from 'node:fs';export default ()=>{{if(fs.readFileSync('{f}','utf8')!=='mine')throw Error('setup')}};")); },
            24 => prefix="if(fs.readFileSync(Buffer.from(f),'utf8')!=='mine')throw Error('buffer path');".into(),
            25 => {prefix="if(fs.readFileSync(f.toUpperCase(),'utf8')!=='mine')throw Error('case');".into();},
            26 => { prefix="if(fs.readFileSync('.tmp/link','utf8')!=='mine')throw Error('link');".into(); },
            27 => {config="export default {test:{cache:false,isolate:false,include:['*.test.mjs'],maxWorkers:1}};".into();t.write("b.test.mjs",&format!("import {{it}} from 'vitest';import fs from 'node:fs';it('reader',()=>{{if(fs.readFileSync('{f}','utf8')!=='mine')throw Error('other test')}});"));},
            28 => {suffix=read.clone();},
            29 => {prefix="if(!fs.existsSync(f))throw Error('beforeAll');".into();},
            _=>unreachable!()
        }
        let mut body=format!("fs.mkdirSync('.tmp/nested',{{recursive:true}});const f='{f}';{prefix}{write}{read}{suffix}");
        if family==29 {body=format!("fs.mkdirSync('.tmp/nested',{{recursive:true}});const f='{f}';{write}{read}");}
        scratch::project(&t,".tmp/\n",&[],&[&f,".tmp/nested/other",".tmp/source"],&body);
        t.write(&f,"mine");t.write(".tmp/nested/other","mine");t.write(".tmp/source","mine");
        t.write("vitest.config.mjs",&config);
        if family==25 { let p=root.join(f.to_uppercase());fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,"mine").unwrap();mutate=f.to_uppercase(); }
        if family==26 {std::os::unix::fs::symlink(format!("nested/{}",root.join(&f).file_name().unwrap().to_string_lossy()),root.join(".tmp/link")).unwrap();}
        if family==22 {fs::copy(std::env::var("ORACLE_ADDON").unwrap(),root.join("addon.node")).unwrap();}
        if family==29 {let text=fs::read_to_string(root.join("a.test.mjs")).unwrap();t.write("a.test.mjs",&format!("import {{beforeAll}} from 'vitest';beforeAll(()=>{{if(!fs.existsSync('{f}'))throw Error('beforeAll')}});{text}"));}
        scratch::git(&t,&["add","--all"]);
        // Force a known regular, non-executable file at launch.
        fs::set_permissions(root.join(&f),fs::Permissions::from_mode(0o644)).unwrap();
        let mut producer_verified=false;
        if family<=5 {
            let obs=t.0.join("raw-observations");fs::create_dir(&obs).unwrap();
            let settings=object!{"out"=>obs.to_string_lossy().to_string(),"root"=>root.to_string_lossy().to_string(),"skip"=>array![],"file"=>root.join("a.test.mjs").to_string_lossy().to_string()};
            let raw=Command::new(&node).arg("--import").arg(concat!(env!("CARGO_MANIFEST_DIR"),"/../../../plugins/claude-code/dist/observe/recorder.cjs")).args(["--input-type=module","-e"]).arg(format!("import fs from 'node:fs';{body}")).current_dir(&root).env("SQUEAL_OBSERVE",settings.to_string()).output().unwrap();
            assert!(raw.status.success(),"{}",String::from_utf8_lossy(&raw.stderr));
            for f in fs::read_dir(&obs).unwrap() {let text=fs::read_to_string(f.unwrap().path()).unwrap();for line in text.lines(){if let Ok(v)=squeal_json::parse(line){producer_verified|=v["v"].as_array().is_some_and(|p|!p.is_empty());}}}
        }
        let mut e=WorktreeEngine::start(t.reg(),Seed::default(),0).unwrap();
        let mut proofs=0;let mut starts=0;
        settle(&mut e,20_000,&mut proofs,&mut starts);
        let before=current_pass(&e);
        if before && producer_verified {accepted+=1;}
        // A separate cold clone sees exactly the mutation, before Squeal can rewrite it.
        let cold=t.0.join("cold");
        let status=Command::new("cp").args(["-a"]).arg(&root).arg(&cold).status().unwrap();assert!(status.success());
        let mutation=if family==9 {0} else {((salt>>17)%5) as usize};
        for r in [&root,&cold] {
            let p=r.join(&mutate);
            match mutation {
                0=>{fs::write(r.join(".tmp/nested/extra"),"extra").unwrap();if family!=9{fs::write(&p,"other").unwrap();}},
                1=>{fs::remove_file(&p).unwrap();},
                2=>{fs::write(&p,"other").unwrap();},
                3=>{fs::set_permissions(&p,fs::Permissions::from_mode(0o444)).unwrap();},
                _=>{fs::remove_file(&p).unwrap();std::os::unix::fs::symlink("other",&p).unwrap();},
            }
        }
        let cold_out=Command::new(&node).arg(concat!(env!("CARGO_MANIFEST_DIR"),"/../../../node_modules/vitest/vitest.mjs")).args(["run","--maxWorkers=1"]).current_dir(&cold).env_remove("NODE_OPTIONS").env_remove("SQUEAL_OBSERVE").output().unwrap();
        let cold_pass=cold_out.status.success();
        e.reconcile();settle(&mut e,20_000,&mut proofs,&mut starts);
        let after=current_pass(&e);let wrong=before && after && !cold_pass;
        if wrong {wrongs+=1;}
        println!("ORACLE {}",object!{"i"=>i as i64,"family"=>family as i64,"mutation"=>mutation as i64,"producerVerified"=>producer_verified,"before"=>before,"currentPass"=>after,"coldPass"=>cold_pass,"verifiedSeen"=>proofs as i64,"starts"=>starts as i64,"wrongPass"=>wrong,"coldTail"=>if wrong {String::from_utf8_lossy(&cold_out.stdout).chars().rev().take(1200).collect::<String>().chars().rev().collect::<String>()} else {String::new()}});
        e.shutdown().unwrap();
    }
    println!("ORACLE_SUMMARY {}",object!{"shard"=>shard as i64,"fixtures"=>60,"acceptedWithProof"=>accepted as i64,"wrongPasses"=>wrongs as i64});
}
