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
    while queued(&h,1)<3 {
        h.trees[1].turn();
        assert!(Instant::now()<end,"no queue {:?}", h.trees[1].engine().status());
    }
    eprintln!("before commit peer queued={}",queued(&h,1));
    partial(&mut h,0,&mut r);
    point(&mut h,0,"partial commit next to peer queue");
    h.check(1,"peer after commit",false);
    settled(&mut h,0);
    save(&mut h,0,&mut r);
    point(&mut h,0,"same bytes commit");
    h.check(1,"peer after unchanged commit",false);
    assert!(queued(&h,1)>=3);
    world::put(&h.root(1),"src/m4.mjs","export default 8;\n");
    point(&mut h,1,"peer revision advances around its queue");
    h.trees[1].journal().engine_mut().hold_until(None);
    for at in [1,0] {
        settled(&mut h,at);
        assert_eq!(queued(&h,at),0);
        eprintln!("after release tree={at} queued=0");
    }
    finish(h);
}
