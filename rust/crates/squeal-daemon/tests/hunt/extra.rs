use super::{Hunt, world, steps::Step, Random, DIRECTLY, Life, Instant, Duration, Command, Path, fs};
use crate::common::git;

pub const STEPS: &[Step] = &[
    Step { name: "amend", weight: 2, run: amend },
    Step { name: "partial", weight: 5, run: partial },
    Step { name: "roundtrip", weight: 3, run: roundtrip },
    Step { name: "merge", weight: 3, run: merge },
    Step { name: "winner", weight: 4, run: winner },
    Step { name: "ignore", weight: 2, run: ignore },
    Step { name: "save", weight: 5, run: save },
];
fn head(root: &Path) -> String {
    let out = Command::new("git").current_dir(root).args(["rev-parse", "HEAD"]).output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap().trim().into()
}
fn save(h: &mut Hunt, at: usize, _: &mut Random) -> String {
    let p = h.root(at);
    git(&p, &["add","-A"]);
    git(&p, &["commit","--allow-empty","-qm","snapshot"]);
    let x = head(&p);
    h.heads.push(x.clone());
    x
}
fn amend(h: &mut Hunt, at: usize, _: &mut Random) -> String {
    git(&h.root(at), &["commit","--amend","--allow-empty","-qm", &format!("edit {}",h.fresh())]);
    head(&h.root(at))
}
fn partial(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let p = h.root(at);
    let n = h.fresh();
    let v = r.of(&[1,2,3,4]);
    world::put(&p,"src/m0.mjs",&format!("export default {v}; // {n}\n"));
    world::put(&p,"src/m1.mjs",&format!("export default {}; // {n}\n",v+1));
    git(&p,&["add","src/m0.mjs","src/m1.mjs"]);
    git(&p,&["commit","-qm","just m1","--only","--","src/m1.mjs"]);
    format!("m1 committed; m0={v} staged")
}
fn split(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let start = save(h,at,r);
    let p = h.root(at);
    git(&p,&["checkout","-q","--detach",&start]);
    let n = h.fresh();
    world::put(&p,"src/m2.mjs",&format!("export default 3; // {n}\n"));
    git(&p,&["commit","-qam","side"]);
    let other = head(&p);
    git(&p,&["checkout","-q","--detach",&start]);
    other
}
fn roundtrip(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let side = split(h,at,r);
    format!("away to {side} and back")
}
fn merge(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let side = split(h,at,r);
    let p = h.root(at);
    world::put(&p,"src/m3.mjs",&format!("export default 5; // {}\n",h.fresh()));
    git(&p,&["commit","-qam","local"]);
    git(&p,&["merge","-q","--no-ff","--no-edit",&side]);
    format!("merged {side}")
}
fn winner(h: &mut Hunt, at: usize, _: &mut Random) -> String {
    let p = h.root(at);
    let file = p.join("src/w.mjs");
    if file.exists() { fs::remove_file(file).unwrap(); "removed w.mjs".into() }
    else { world::put(&p,"src/w.mjs","export default 3;\n"); "added w.mjs before w.js".into() }
}
fn ignore(h: &mut Hunt, at: usize, _: &mut Random) -> String {
    let p = h.root(at);
    let n = h.fresh();
    let old = fs::read_to_string(p.join(".gitignore")).unwrap();
    world::put(&p, ".gitignore", &format!("{old}src/m0.mjs\nignored-{n}.txt\n"));
    world::put(&p, &format!("ignored-{n}.txt"), "not listed");
    "ignored a tracked module and an untracked file".into()
}

fn point(h: &mut Hunt, at: usize, note: &str) {
    h.log.push(note.into());
    let narrow = h.trees[at].look();
    eprintln!("POINT {note} narrow={narrow:?}");
    h.check(at, DIRECTLY, false);
}
fn settled(h: &mut Hunt, at: usize) {
    assert!(h.settle(at));
    let root = h.root(at);
    assert_eq!(world::plain(&root),world::truth(&root));
    h.compare_readers(at);
    eprintln!("SETTLED {at} {:?}", h.counts);
}
fn finish(h: Hunt) { h.trees.into_iter().for_each(Life::end); }

#[test] #[ignore]
fn extension() {
    let mut h = Hunt::new(7001);
    let mut r = Random::seeded(7001);
    winner(&mut h,0,&mut r);
    point(&mut h,0,"w.mjs takes precedence over w.js");
    settled(&mut h,0);
    world::put(&h.root(0),"src/w.mjs","export default 2;\n");
    point(&mut h,0,"new reader follows the new name");
    settled(&mut h,0);
    winner(&mut h,0,&mut r);
    point(&mut h,0,"winner disappears");
    settled(&mut h,0);
    finish(h);
}
#[test] #[ignore]
fn directory() {
    let mut h = Hunt::new(7002);
    let p = h.root(0);
    world::put(&p,"src/dir.js","export default 5;\n");
    git(&p,&["add","src/dir.js"]);
    git(&p,&["commit","-qm","file before folder"]);
    point(&mut h,0,"committed dir.js shadows dir/index.js");
    settled(&mut h,0);
    git(&p,&["mv","src/dir.js","src/DIR.js"]);
    point(&mut h,0,"case rename back to index");
    settled(&mut h,0);
    std::os::unix::fs::symlink("DIR.js",p.join("src/dir.js")).unwrap();
    point(&mut h,0,"symlink above index");
    settled(&mut h,0);
    finish(h);
}
#[test] #[ignore]
fn partial_ignore() {
    let mut h = Hunt::new(7003);
    let p = h.root(0);
    let mut r = Random::seeded(7003);
    ignore(&mut h,0,&mut r);
    point(&mut h,0,"new gitignore rules");
    settled(&mut h,0);
    partial(&mut h,0,&mut r);
    point(&mut h,0,"ignored but tracked m0 staged beside committed m1");
    settled(&mut h,0);
    save(&mut h,0,&mut r);
    point(&mut h,0,"commit the rest, same contents");
    settled(&mut h,0);
    amend(&mut h,0,&mut r);
    world::put(&p,"tsconfig.json",r#"{"compilerOptions":{"allowJs":true}}"#);
    point(&mut h,0,"amend with new tsconfig");
    settled(&mut h,0);
    finish(h);
}
fn queued(h: &Hunt, at: usize) -> i64 {
    h.repo.read(|tx| tx.query_row("SELECT count(*) FROM test_file_keys WHERE worktree_id=? AND pending='queued'", [&h.trees[at].id], |r|r.get(0)))
}
fn engine_waiting(h: &Hunt, at: usize) -> usize {
    h.trees[at].engine().status().files.into_iter().filter(|f| f.phase == Some(squeal_scheduler::Phase::Queued)).count()
}
fn listed(h: &mut Hunt, note: &str) {
    let end = Instant::now()+Duration::from_secs(30);
    loop {
        h.trees[1].turn();
        let stats: (i64,i64,i64,i64,i64) = h.repo.read(|tx|tx.query_row("WITH last AS (SELECT max(number) n FROM revisions WHERE worktree_id=?1) SELECT n,CAST((SELECT value FROM meta WHERE key='refined.'||?1) AS INTEGER),sum(pending IS 'queued'),sum(pending IS 'queued' AND key IS NOT NULL AND revision=n),sum(pending IS NULL AND key IS NOT NULL AND revision<n) FROM test_file_keys,last WHERE worktree_id=?1",[&h.trees[1].id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))));
        if h.trees[1].engine().control().ready && engine_waiting(h,1)>=3 && stats.1==stats.0 {
            eprintln!("QUEUE {note} revision,refined,owed,at_last,kept={stats:?}");
            assert_eq!(stats.2,3); assert_eq!(stats.3,3);
            if note=="unread" && std::env::var("BUILD").unwrap()=="clean" { assert_eq!(stats.4,24); }
            break;
        }
        assert!(Instant::now()<end,"{note}: no listing {stats:?} queued={}",engine_waiting(h,1));
    }
    h.check(1,note,false);
}
#[test] #[ignore]
fn sibling() {
    let mut h = Hunt::new(7004);
    let mut r = Random::seeded(7004);
    h.trees[1].hold();
    for i in 0..3 {
        world::put(&h.root(1),&format!("src/m{i}.mjs"),"export default 7;\n");
    }
    point(&mut h,1,"peer misses at three keys");
    let end = Instant::now()+Duration::from_secs(30);
    while engine_waiting(&h,1)<3 {
        h.trees[1].turn();
        assert!(Instant::now()<end,"no scheduler queue");
    }
    eprintln!("QUEUE scheduled={} persisted={}",engine_waiting(&h,1),queued(&h,1));
    h.trees[1].restart(&h.repo,"handover",false);
    h.trees[1].hold();
    eprintln!("QUEUE after retirement={}",queued(&h,1));
    listed(&mut h,"handover");
    partial(&mut h,0,&mut r);
    point(&mut h,0,"partial commit next to peer queue");
    h.check(1,"peer after commit",false);
    settled(&mut h,0);
    save(&mut h,0,&mut r);
    point(&mut h,0,"same bytes commit");
    h.check(1,"peer after unchanged commit",false);
    assert_eq!(queued(&h,1),3);
    world::put(&h.root(1),"tracked","nobody reads this");
    point(&mut h,1,"peer unread revision around its queue");
    listed(&mut h,"unread");
    world::put(&h.root(1),"src/m4.mjs","export default 9;\n");
    point(&mut h,1,"peer after revision before listing");
    assert_eq!(queued(&h,1),3);
    h.trees[1].restart(&h.repo,"crash",true);
    h.trees[1].hold();
    eprintln!("QUEUE after crash={}",queued(&h,1));
    listed(&mut h,"recovered");
    h.trees[1].journal().engine_mut().hold_until(None);
    for at in [1,0] {
        settled(&mut h,at);
        assert_eq!(queued(&h,at),0);
        assert_eq!(engine_waiting(&h,at),0);
        eprintln!("QUEUE after release tree={at} queued=0");
    }
    finish(h);
}

pub const MORE: &[Step] = &[
    Step { name: "add", weight: 14, run: addition },
    Step { name: "rename", weight: 14, run: rename },
    Step { name: "link", weight: 14, run: link },
];
fn addition(h:&mut Hunt, at:usize, r:&mut Random) -> String {
    let p=h.root(at);
    let name=format!("n{}.test.mjs",h.fresh());
    world::put(&p,&name,&world::imports(r.below(world::MODULES)));
    format!("added {name}")
}
fn rename(h:&mut Hunt, at:usize, _: &mut Random) -> String {
    let p=h.root(at);
    let (a,b)=(p.join("src/dir.js"),p.join("src/DIR.js"));
    if a.exists() { fs::rename(a,b).unwrap(); "dir.js to DIR.js".into() }
    else {
        if !b.exists(){world::put(&p,"src/DIR.js","export default 3;\n");}
        fs::rename(b,a).unwrap(); "DIR.js to dir.js".into()
    }
}
fn link(h:&mut Hunt, at:usize, r:&mut Random) -> String {
    let p=h.root(at).join("src/w.mjs");
    let to=r.of(&["m0.mjs","m1.mjs","m2.mjs","m3.mjs"]);
    if p.exists() {fs::remove_file(&p).unwrap();}
    std::os::unix::fs::symlink(to,p).unwrap();
    format!("w.mjs -> {to}")
}

fn committed(h:&mut Hunt, note:&str) {
    let p=h.root(0);
    git(&p,&["add","-A"]);
    git(&p,&["commit","--allow-empty","-qm",note]);
    checkpoint(h,note);
}
fn checkpoint(h:&mut Hunt, note:&str){
    point(h,0,note);
    let warm=Hunt::readers(&h.repo,&h.trees[0].id);
    eprintln!("RETAINED {note} proven-readers={} head={}",warm.len(),head(&h.root(0)));
    for (file,paths) in warm { assert_eq!(Some(&paths),h.paths.get(&file),"reader of {file} after {note}"); }
    settled(h,0);
}
fn broad(h:&mut Hunt,note:&str){
    let p=h.root(0);
    git(&p,&["add","-A"]);
    git(&p,&["commit","-qm",note]);
    let nar=h.trees[0].look();
    let id=&h.trees[0].id;
    let (keys,states):(i64,i64)=h.repo.read(|tx|tx.query_row("SELECT count(key),(SELECT count(*) FROM known_states s WHERE worktree_id=?1 AND validity='current') FROM test_file_keys WHERE worktree_id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?))));
    eprintln!("BROAD {note} narrow={nar:?} keyed={keys} current={states}");
    if keys!=0 || states!=0 {
        h.log.push(note.into());
        h.check(0,DIRECTLY,false);
        panic!("expected broad {note}");
    }
}
#[test] #[ignore]
fn manifests(){
    let n=super::number("HUNT_SEED",1);
    if n==1 {
        for (note,body) in [
          ("exports",r#"{"type":"module","private":true,"exports":"./src/m1.mjs"}"#),
          ("imports",r##"{"type":"module","private":true,"imports":{"#via":"./src/m2.mjs"}}"##),
          ("main",r#"{"type":"module","private":true,"main":"./src/m3.mjs"}"#),
          ("type",r#"{"type":"commonjs","private":true}"#),
          ("workspaces",r#"{"type":"module","private":true,"workspaces":["packages/*"]}"#)
        ] {
            let mut h=Hunt::new(7200);
            world::put(&h.root(0),"package.json",body);
            broad(&mut h,note);
            finish(h);
        }
        return;
    }
    let mut h=Hunt::new(7214);
    let p=h.root(0);
    world::put(&p,"src/odd.mjs","export default 5;\n");
    if n==2 {
        let mut pkg=String::from(r##"{"name":"probe-app","private":true,"type":"module","main":"./src/m1.mjs","imports":{"#via":"./src/m2.mjs"},"exports":"./src/m3.mjs"}"##);
        world::put(&p,"package.json",&pkg);
        for (test,import) in [("exported","probe-app"),("imported","#via")] {
            world::put(&p,&format!("{test}.test.mjs"),&world::test(&format!("import v from '{import}';test('via',()=>even(v));\n")));
        }
        committed(&mut h,"initial imports and exports");
        for (name,old,new) in [("exports","m3.mjs","odd.mjs"),("imports","m2.mjs","odd.mjs"),("main","m1.mjs","odd.mjs")] {
            pkg=pkg.replace(old,new);
            world::put(&p,"package.json",&pkg);
            committed(&mut h,name);
        }
    } else if n==3 {
        world::put(&p,"tsconfig.json",r#"{"compilerOptions":{"paths":{"@mod":["./src/m0.mjs"]}}}"#);
        world::put(&p,"vite.config.mjs","export default {};\n");
        committed(&mut h,"initial tsconfig and vite");
        for (note,file,body) in [
            ("paths","tsconfig.json",r#"{"compilerOptions":{"paths":{"@mod":["./src/odd.mjs"]}}}"#),
            ("vite alias","vite.config.mjs","export default {resolve:{alias:{'@mod':'./src/odd.mjs'}}};\n"),
            ("vitest define","vitest.config.mjs",&world::config(3)),
            ("lock","package-lock.json",r#"{"lockfileVersion":3,"name":"probe-app"}"#),
            ("ignore",".gitignore","node_modules\n.build/\nsrc/m0.mjs\n")
        ] {
            world::put(&p,file,body);
            committed(&mut h,note);
        }
    }
    finish(h);
}
#[test] #[ignore]
fn topology(){
    use std::os::unix::fs::{symlink,PermissionsExt};
    let mut h=Hunt::new(7215);
    let p=h.root(0);
    world::put(&p,".gitattributes","src/*.mjs text\n");
    world::put(&p,"src/odd.mjs","export default 7;\n");
    symlink("m0.mjs",p.join("src/w.mjs")).unwrap();
    committed(&mut h,"initial topology");
    world::put(&p,".gitattributes","src/*.mjs -text\n");
    committed(&mut h,"attributes");
    fs::set_permissions(p.join("src/m0.mjs"),fs::Permissions::from_mode(0o755)).unwrap();
    committed(&mut h,"mode only");
    fs::remove_file(p.join("src/w.mjs")).unwrap();
    symlink("odd.mjs",p.join("src/w.mjs")).unwrap();
    committed(&mut h,"retarget link");
    git(&p,&["mv","src/w.mjs","src/W.mjs"]);
    committed(&mut h,"case only");
    git(&p,&["mv","src/W.mjs","src/w.mjs"]);
    committed(&mut h,"case back");
    git(&p,&["sparse-checkout","set","--no-cone","/*","!/src/w.mjs"]);
    assert!(!p.join("src/w.mjs").exists());
    git(&p,&["commit","--allow-empty","-qm","sparse"]);
    checkpoint(&mut h,"sparse drop winner");
    git(&p,&["sparse-checkout","disable"]);
    assert!(p.join("src/w.mjs").exists());
    committed(&mut h,"sparse restore winner");
    finish(h);
}
#[test] #[ignore]
fn pointer(){
    let mut h=Hunt::new(7216);
    let p=h.root(0);
    let sub=p.join("nested");
    fs::create_dir(&sub).unwrap();
    git(&sub,&["init","-q"]);
    world::put(&sub,"leaf","content");
    git(&sub,&["add","leaf"]);
    git(&sub,&["commit","-qm","start"]);
    committed(&mut h,"first gitlink");
    git(&sub,&["commit","-qm","pointer","--allow-empty"]);
    git(&p,&["add","nested"]);
    git(&p,&["commit","-qm","pointer change"]);
    checkpoint(&mut h,"gitlink changes but same bytes");
    finish(h);
}
#[test] #[ignore]
fn subimport(){
    let mut h=Hunt::new(7217);
    let p=h.root(0);
    let sub=p.join("nested");
    fs::create_dir(&sub).unwrap();
    git(&sub,&["init","-q"]);
    world::put(&sub,"q.js","export default 2;\n");
    git(&sub,&["add","q.js"]);
    git(&sub,&["commit","-qm","original"]);
    world::put(&p,"sub.test.mjs",&world::test("import v from './nested/q';test('sub',()=>even(v));\n"));
    committed(&mut h,"read nested repo");
    world::put(&sub,"q.mjs","export default 3;\n");
    git(&sub,&["add","q.mjs"]);
    git(&sub,&["commit","-qm","new winner inside submodule"]);
    committed(&mut h,"changed gitlink to shadow");
    finish(h);
}
#[test] #[ignore]
fn hidden(){
    let mut h=Hunt::new(7218);
    let p=h.root(0);
    world::put(&p,".build/lib/q.js","export default 2;\n");
    world::put(&p,"hidden.test.mjs",&world::test("import v from './.build/lib/q';test('hidden',()=>even(v));\n"));
    committed(&mut h,"read ignored file");
    world::put(&p,".build/lib/q.mjs","export default 3;\n");
    committed(&mut h,"empty commit and new ignored winner");
    finish(h);
}
