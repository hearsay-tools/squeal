//! Second review of 1214: named cases. They print, and never stop at a finding,
//! so that the base and the head can be laid side by side.
use super::{Command, Duration, Hunt, Instant, Keys, Life, Path, fs, world};
use crate::common::git;
use std::collections::BTreeMap;

type Truth = BTreeMap<String, bool>;

fn say(body: &str) -> String { world::test(&format!("test('t',()=>{{{body}}});\n")) }
fn put(h: &Hunt, path: &str, text: &str) { world::put(&h.root(0), path, text); }
fn save(h: &Hunt, note: &str) {
    git(&h.root(0), &["add", "-A"]);
    git(&h.root(0), &["commit", "--allow-empty", "-qm", note]);
}
fn head(p: &Path) -> String {
    let out = Command::new("git").current_dir(p).args(["rev-parse", "HEAD"]).output().unwrap();
    String::from_utf8(out.stdout).unwrap().trim().into()
}

/// What the store calls current, against a cold engine and plain Vitest.
fn audit(h: &mut Hunt, at: usize, note: &str, when: &str, truth: &Truth) {
    let id = h.trees[at].id.clone();
    let (unlooked, keys, says, refined): (bool, Keys, Truth, Option<String>) = h.repo.read(|tx| {
        let mark = squeal_store::repos::unlooked_meta_key(&id);
        let unlooked = tx.query_row("SELECT EXISTS(SELECT 1 FROM meta WHERE key=?)", [&mark], |r| r.get(0))?;
        let keys = tx.prepare("SELECT path,key FROM test_file_keys WHERE worktree_id=? AND key IS NOT NULL")?
            .query_map([&id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Keys>>()?;
        let says = tx.prepare("SELECT c.test_path,min(s.outcome='pass') FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND s.validity='current' GROUP BY c.test_path")?
            .query_map([&id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Truth>>()?;
        let refined = tx.query_row("SELECT max(CAST(value AS TEXT)) FROM meta WHERE key='refined.'||?", [&id], |r| r.get(0))?;
        Ok((unlooked, keys, says, refined))
    });
    h.log.push(format!("{note} {when}"));
    let cold = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| h.cold(at))).unwrap_or_else(|_| {
        eprintln!("NOCOLD {note} {when}");
        keys.clone()
    });
    let mut bad = vec![];
    for (file, pass) in &says {
        let (key, right) = (keys.get(file), truth.get(file));
        if key.is_none() || cold.get(file) != key || right != Some(pass) {
            bad.push(format!("{file} says={pass} plain={right:?} oldkey={}", cold.get(file) != key));
        }
    }
    let fails: Vec<_> = truth.iter().filter(|(_, p)| !**p).map(|(f, _)| f.as_str()).collect();
    eprintln!("AUDIT {} | {note} | tree{at} {when} unlooked={unlooked} keyed={} current={} of={} refined={refined:?} plainfails={fails:?} BAD={bad:?}",
        std::env::var("BUILD").unwrap(), keys.len(), says.len(), truth.len());
}
fn after(h: &mut Hunt, at: usize, note: &str) {
    let narrow = h.trees[at].look();
    let truth = world::plain(&h.root(at));
    eprintln!("LOOK {} | {note} | tree{at} narrow={narrow:?} head={}", std::env::var("BUILD").unwrap(), head(&h.root(at)));
    audit(h, at, note, "direct", &truth);
}
fn settled(h: &mut Hunt, at: usize, note: &str) {
    let truth = world::plain(&h.root(at));
    let whole = h.trees[at].settle(truth.len());
    if !whole { eprintln!("UNSETTLED {note}"); }
    audit(h, at, note, "settled", &truth);
}
fn both(h: &mut Hunt, note: &str) { after(h, 0, note); settled(h, 0, note); }
fn step(h: &mut Hunt, note: &str, files: &[(&str, &str)]) {
    for (path, text) in files { put(h, path, text); }
    save(h, note);
    both(h, note);
}
fn finish(h: Hunt) { h.trees.into_iter().for_each(Life::end); eprintln!("CASES DONE"); }

/// Contents of files that exist, which change what an import finds or means.
#[test] #[ignore]
fn contents() {
    let mut h = Hunt::new(8101);
    let import = |from: &str| world::test(&format!("import v from '{from}';test('t',()=>even(v));\n"));
    let class = "class A{ v:any; constructor(){this.v=2} }\nclass B extends A { v:any }\nexport default (new B() as any).v;\n";
    let config = "import c from './cfg/val.mjs';\nexport default {define:{__CONF__:c},test:{cache:false,include:['*.test.mjs']}};\n";
    for (path, text) in [
        ("packages/m/package.json", r#"{"name":"m-pkg","type":"module","main":"./one.mjs"}"#),
        ("packages/i/package.json", r##"{"name":"i-pkg","type":"module","imports":{"#v":"./one.mjs"}}"##),
        ("packages/e/package.json", r#"{"name":"e-pkg","type":"module","exports":"./one.mjs"}"#),
        ("packages/t/package.json", r#"{"name":"t-pkg","type":"commonjs"}"#),
        ("packages/i/in.mjs", "import v from '#v';\nexport default v;\n"),
        ("packages/e/in.mjs", "import v from 'e-pkg';\nexport default v;\n"),
        ("packages/t/run.js", "const fs=require('fs');console.log(fs.readFileSync(__dirname+'/data.txt','utf8').trim())\n"),
        ("packages/t/data.txt", "2\n"), ("packages/t/cat.txt", "2\n"), ("packages/t/unread.txt", "2\n"),
        ("packages/ts/x.ts", class),
        ("packages/ts/tsconfig.json", r#"{"extends":"../../conf/base.json"}"#),
        ("conf/base.json", r#"{"compilerOptions":{"useDefineForClassFields":false}}"#),
        ("cfg/val.mjs", "export default '2';\n"), ("vitest.config.mjs", config),
        ("la/v.mjs", "export default 2;\n"), ("lb/v.mjs", "export default 3;\n"),
        ("crlf.txt", "a\nb\n"), (".gitattributes", "crlf.txt text eol=lf\n"),
        ("src/late.txt", "2\n"), ("src/.gitignore", "zzz\n"),
        ("main.test.mjs", &import("./packages/m")), ("import.test.mjs", &import("./packages/i/in.mjs")),
        ("export.test.mjs", &import("./packages/e/in.mjs")), ("ts.test.mjs", &import("./packages/ts/x.ts")),
        ("dirlink.test.mjs", &import("./ld/v.mjs")),
        ("crlf.test.mjs", &say("if(fs.readFileSync('crlf.txt','utf8').includes('\\r'))throw Error('cr')")),
        ("helper.test.mjs", &format!("import {{execFileSync}} from 'node:child_process';\n{}", say("even(execFileSync(process.execPath,['packages/t/run.js'],{encoding:'utf8'}))"))),
        ("cat.test.mjs", &format!("import {{execFileSync}} from 'node:child_process';\n{}", say("even(execFileSync('/bin/cat',['packages/t/cat.txt'],{encoding:'utf8'}))"))),
    ] { put(&h, path, text); }
    for d in ["m", "i", "e"] {
        put(&h, &format!("packages/{d}/one.mjs"), "export default 2;\n");
        put(&h, &format!("packages/{d}/odd.mjs"), "export default 3;\n");
    }
    std::os::unix::fs::symlink("la", h.root(0).join("ld")).unwrap();
    save(&h, "world");
    both(&mut h, "world");
    // Once more with nothing new, so that each key has what its run read.
    step(&mut h, "empty", &[]);
    step(&mut h, "nested main", &[("packages/m/package.json", r#"{"name":"m-pkg","type":"module","main":"./odd.mjs"}"#)]);
    step(&mut h, "nested imports", &[("packages/i/package.json", r##"{"name":"i-pkg","type":"module","imports":{"#v":"./odd.mjs"}}"##)]);
    step(&mut h, "nested exports", &[("packages/e/package.json", r#"{"name":"e-pkg","type":"module","exports":"./odd.mjs"}"#)]);
    step(&mut h, "nested type, helper process", &[("packages/t/package.json", r#"{"name":"t-pkg","type":"module"}"#)]);
    step(&mut h, "nested type back", &[("packages/t/package.json", r#"{"name":"t-pkg","type":"commonjs"}"#)]);
    step(&mut h, "file of a node helper", &[("packages/t/data.txt", "3\n")]);
    step(&mut h, "file of a cat helper", &[("packages/t/cat.txt", "3\n")]);
    step(&mut h, "script of a helper", &[("packages/t/run.js", "console.log(4)\n")]);
    step(&mut h, "tsconfig base by extends", &[("conf/base.json", r#"{"compilerOptions":{"useDefineForClassFields":true}}"#)]);
    step(&mut h, "tsconfig drops extends", &[("packages/ts/tsconfig.json", r#"{"compilerOptions":{"useDefineForClassFields":false}}"#)]);
    step(&mut h, "file that the config imports", &[("cfg/val.mjs", "export default '3';\n")]);
    step(&mut h, "nested gitignore, no match", &[("src/.gitignore", "zzz\nyyy\n")]);
    step(&mut h, "nested gitignore, a tracked file", &[("src/.gitignore", "zzz\nm0.mjs\n")]);
    step(&mut h, "and an edit of that file", &[("src/m0.mjs", "export default 3;\n")]);
    put(&h, ".gitattributes", "crlf.txt text eol=crlf\n");
    fs::remove_file(h.root(0).join("crlf.txt")).unwrap();
    git(&h.root(0), &["checkout", "-q", "--", "crlf.txt"]);
    save(&h, "attributes make crlf");
    both(&mut h, "attributes make crlf");
    fs::remove_file(h.root(0).join("ld")).unwrap();
    std::os::unix::fs::symlink("lb", h.root(0).join("ld")).unwrap();
    save(&h, "folder link target");
    both(&mut h, "folder link target");
    // A test that has a key and no result yet.
    h.trees[0].hold();
    put(&h, "unread.test.mjs", &say("even(fs.readFileSync('packages/t/unread.txt','utf8'))"));
    save(&h, "test without result");
    after(&mut h, 0, "test without result");
    let end = Instant::now() + Duration::from_secs(30);
    while !h.trees[0].engine().control().ready || h.trees[0].engine().pending().is_some() {
        assert!(Instant::now() < end); h.trees[0].turn();
    }
    put(&h, "packages/t/unread.txt", "3\n");
    save(&h, "its file, that nobody read");
    after(&mut h, 0, "its file, that nobody read");
    h.trees[0].journal().engine_mut().hold_until(None);
    settled(&mut h, 0, "its file, that nobody read");
    step(&mut h, "its file again", &[("packages/t/unread.txt", "4\n")]);
    finish(h);
}

/// Two projects: what one of them sets up belongs to a quarter of the files.
#[test] #[ignore]
fn projects() {
    let mut h = Hunt::new(8102);
    let config = "import b from './b/conf.mjs';\nexport default {test:{cache:false,projects:[
 {define:{__CONF__:\"'2'\"},test:{name:'a',include:['*.test.mjs']}},
 {define:{__B__:b},test:{name:'b',include:['b/*.test.mjs'],setupFiles:['./b/setup.mjs']}}]}};\n";
    put(&h, "vitest.config.mjs", config);
    put(&h, "b/conf.mjs", "export default '2';\n");
    put(&h, "b/setup.mjs", "import v from './dep.mjs';\nglobalThis.S=v;\nglobalThis.T=2;\n");
    put(&h, "b/dep.mjs", "export default 2;\n");
    put(&h, "b/s0.test.mjs", &say("even(globalThis.S)"));
    put(&h, "b/s1.test.mjs", &say("even(globalThis.T)"));
    put(&h, "b/s2.test.mjs", &say("even(__B__)"));
    save(&h, "world");
    both(&mut h, "world");
    step(&mut h, "empty", &[]);
    step(&mut h, "import of the setup file", &[("b/dep.mjs", "export default 3;\n")]);
    step(&mut h, "setup file", &[("b/setup.mjs", "import v from './dep.mjs';\nglobalThis.S=v;\nglobalThis.T=3;\n")]);
    step(&mut h, "import of the config", &[("b/conf.mjs", "export default '3';\n")]);
    step(&mut h, "setup back", &[("b/dep.mjs", "export default 4;\n")]);
    finish(h);
}

fn module(h: &Hunt, at: usize, n: usize, v: usize) {
    world::put(&h.root(at), &format!("src/m{n}.mjs"), &format!("export default {v};\n"));
}
/// HEAD moves beside something else.
#[test] #[ignore]
fn moved() {
    let mut h = Hunt::new(8103);
    let p = h.root(0);
    let g = |args: &[&str]| git(&p, args);
    save(&h, "start"); g(&["branch", "-f", "start"]);
    both(&mut h, "empty");
    g(&["checkout", "-q", "-B", "other"]);
    module(&h, 0, 0, 3); module(&h, 0, 1, 5);
    g(&["commit", "-qam", "other"]);
    g(&["checkout", "-q", "-B", "mine", "start"]);
    both(&mut h, "built a branch, back to the same files");
    g(&["checkout", "-q", "other"]); both(&mut h, "checkout of the same names");
    g(&["checkout", "-q", "mine"]); both(&mut h, "checkout back");
    g(&["checkout", "-q", "other"]); g(&["checkout", "-q", "mine"]); g(&["commit", "-q", "--allow-empty", "-m", "x"]);
    both(&mut h, "away and back and an empty commit");
    module(&h, 0, 2, 3); g(&["commit", "-qa", "--amend", "-m", "amended"]); both(&mut h, "amend with contents");
    g(&["commit", "-q", "--amend", "-m", "again"]); both(&mut h, "amend the message");
    module(&h, 0, 3, 3); g(&["commit", "-qam", "m3"]); both(&mut h, "commit m3");
    g(&["reset", "-q", "--hard", "HEAD~1"]); both(&mut h, "reset hard");
    module(&h, 0, 3, 5); g(&["commit", "-qam", "m3"]); both(&mut h, "commit m3 again");
    g(&["reset", "-q", "--soft", "HEAD~1"]); both(&mut h, "reset soft");
    g(&["commit", "-qam", "m3"]); g(&["reset", "-q", "HEAD~1"]); both(&mut h, "commit and reset mixed");
    module(&h, 0, 3, 2); g(&["commit", "-qam", "m3", "--allow-empty"]); both(&mut h, "m3 good and an empty commit");
    module(&h, 0, 4, 3); g(&["commit", "-qam", "m4"]);
    g(&["rebase", "-q", "other"]); both(&mut h, "rebase onto other");
    module(&h, 0, 5, 3); both(&mut h, "edit, not committed");
    g(&["stash", "push", "-q", "-m", "case"]); g(&["commit", "-q", "--allow-empty", "-m", "y"]);
    both(&mut h, "stashed, and an empty commit");
    g(&["stash", "pop", "-q"]); both(&mut h, "stash pop");
    g(&["stash", "push", "-q", "-m", "case"]); g(&["commit", "-q", "--allow-empty", "-m", "y2"]); g(&["stash", "pop", "-q"]);
    both(&mut h, "stash, commit, pop in one look");
    g(&["commit", "-qam", "m5"]); both(&mut h, "commit of the popped");
    // An edit that is saved and not listed yet, then a commit.
    module(&h, 0, 6, 3); after(&mut h, 0, "edit m6, not listed");
    module(&h, 0, 7, 3); g(&["commit", "-qam", "m6 m7"]); after(&mut h, 0, "commit with m7 before the listing");
    g(&["commit", "-q", "--allow-empty", "-m", "z"]); after(&mut h, 0, "empty commit before the listing");
    settled(&mut h, 0, "three looks before one listing");
    // Part of the changes.
    module(&h, 0, 8, 3); module(&h, 0, 9, 3);
    g(&["commit", "-qm", "m8", "--only", "--", "src/m8.mjs"]); both(&mut h, "only m8 of m8 m9");
    module(&h, 0, 9, 2); module(&h, 0, 8, 2); g(&["commit", "-qam", "rest"]); both(&mut h, "both good again");
    // Two commits before one look.
    module(&h, 0, 10, 3); g(&["commit", "-qam", "m10"]); module(&h, 0, 10, 2); module(&h, 0, 11, 3); g(&["commit", "-qam", "m11"]);
    both(&mut h, "two commits, one look");
    // The second look finds the edit that came between the two.
    g(&["commit", "-q", "--allow-empty", "-m", "e"]); after(&mut h, 0, "empty commit");
    module(&h, 0, 12, 3); both(&mut h, "edit after a kept look");
    // A conflict, and its end.
    g(&["checkout", "-q", "-B", "side"]); module(&h, 0, 13, 3); g(&["commit", "-qam", "side"]);
    g(&["checkout", "-q", "-B", "mine2", "HEAD~1"]); module(&h, 0, 13, 5); g(&["commit", "-qam", "mine2"]);
    let done = Command::new("git").current_dir(&p).args(["merge", "-q", "side"]).output().unwrap();
    assert!(!done.status.success());
    after(&mut h, 0, "conflict");
    module(&h, 0, 13, 2); g(&["commit", "-qam", "resolved"]); both(&mut h, "resolved");
    // The daemon is away.
    for killed in [false, true] {
        h.trees[0].away(killed, &h.repo);
        module(&h, 0, 14, if killed { 4 } else { 3 }); module(&h, 0, 15, if killed { 3 } else { 2 });
        save(&h, "away");
        h.trees[0].back(&h.repo, &format!("back{killed}"));
        let note = format!("commit while the daemon was away, killed {killed}");
        after(&mut h, 0, &note); settled(&mut h, 0, &note);
        module(&h, 0, 16, if killed { 2 } else { 3 }); g(&["commit", "-qam", "next"]);
        both(&mut h, &format!("next commit after {note}"));
    }
    // The other worktree commits at the same moment.
    let q = h.root(1);
    settled(&mut h, 1, "peer at its start");
    module(&h, 0, 17, 3); module(&h, 1, 18, 3);
    g(&["commit", "-qam", "here"]); git(&q, &["commit", "-qam", "there"]);
    h.trees[0].turn(); h.trees[1].turn();
    after(&mut h, 1, "both commit"); after(&mut h, 0, "both commit");
    settled(&mut h, 0, "both commit"); settled(&mut h, 1, "both commit");
    git(&q, &["commit", "-q", "--allow-empty", "-m", "there"]); module(&h, 0, 17, 2); g(&["commit", "-qam", "here"]);
    after(&mut h, 0, "crossed"); after(&mut h, 1, "crossed");
    settled(&mut h, 1, "crossed"); settled(&mut h, 0, "crossed");
    let to = head(&q); g(&["checkout", "-q", "--detach", &to]); both(&mut h, "checkout of what the peer has");
    finish(h);
}

/// A commit while a test runs that reads the file for the first time, before or
/// after the commit.
#[test] #[ignore]
fn running() {
    let mut h = Hunt::new(8104);
    put(&h, "src/late.txt", "2\n"); put(&h, "src/early.txt", "2\n");
    save(&h, "world"); both(&mut h, "world");
    let mut n = 0;
    for (what, file, commit) in [("early", "src/early.txt", true), ("late", "src/late.txt", true), ("early", "src/early.txt", false), ("none", "src/m0.mjs", true)] {
        n += 1;
        put(&h, "src/early.txt", "2\n"); put(&h, "src/late.txt", "2\n"); module(&h, 0, 0, 2);
        save(&h, "reset"); both(&mut h, &format!("reset {n}"));
        let slow = format!("import {{test}} from 'vitest';import fs from 'node:fs';
const even=v=>{{if(Number(String(v).trim())%2!==0)throw Error('odd')}};
test('t{n}',async()=>{{const a=fs.readFileSync('src/early.txt','utf8');fs.writeFileSync('.build/began{n}','');await new Promise(r=>setTimeout(r,4000));even(a);even(fs.readFileSync('src/late.txt','utf8'))}},20000);\n");
        put(&h, &format!("slow{n}.test.mjs"), &slow);
        if commit { save(&h, "slow"); }
        let end = Instant::now() + Duration::from_secs(60);
        while !h.root(0).join(format!(".build/began{n}")).exists() {
            assert!(Instant::now() < end, "never ran"); h.trees[0].turn();
        }
        put(&h, file, if file.ends_with("txt") { "3\n" } else { "export default 3;\n" });
        save(&h, "during");
        let note = format!("{what} file, commit during the run, test saved {commit}");
        let narrow = h.trees[0].look();
        eprintln!("LOOK {} | {note} | narrow={narrow:?} running={}", std::env::var("BUILD").unwrap(), h.trees[0].engine().control().running);
        let truth = world::plain(&h.root(0));
        audit(&mut h, 0, &note, "direct", &truth);
        // And an empty commit while it still runs, or right after it.
        save(&h, "empty during");
        after(&mut h, 0, &format!("{note}, then an empty commit"));
        settled(&mut h, 0, &note);
    }
    finish(h);
}

/// Tests that look at git itself. No edit goes with the commits.
#[test] #[ignore]
fn gitreads() {
    let mut h = Hunt::new(8105);
    let sub = "import {execFileSync} from 'node:child_process';\n";
    let run = |args: &str| format!("execFileSync('/usr/bin/git',[{args}],{{encoding:'utf8'}})");
    put(&h, "count.test.mjs", &format!("{sub}{}", say(&format!("even({})", run("'rev-list','--count','HEAD'")))));
    put(&h, "subject.test.mjs", &format!("{sub}{}", say(&format!("even({})", run("'log','-1','--format=%s'")))));
    put(&h, "clean.test.mjs", &format!("{sub}{}", say(&format!("if({}.includes('m0.mjs'))throw Error('dirty')", run("'status','--porcelain','--untracked-files=no'")))));
    put(&h, "logs.test.mjs", &say("even(fs.readFileSync('.git/logs/HEAD','utf8').trim().split('\\n').length)"));
    put(&h, "headfile.test.mjs", &say("if(!fs.readFileSync('.git/HEAD','utf8').startsWith('ref:'))throw Error('detached')"));
    put(&h, "message.test.mjs", &say("even(fs.readFileSync('.git/COMMIT_EDITMSG','utf8'))"));
    save(&h, "2"); both(&mut h, "world 2");
    save(&h, "4"); both(&mut h, "empty commit 4");
    save(&h, "5"); both(&mut h, "empty commit 5");
    save(&h, "7"); both(&mut h, "empty commit 7");
    module(&h, 0, 0, 4); both(&mut h, "edit m0, not committed");
    save(&h, "8"); both(&mut h, "commit of m0 as 8");
    module(&h, 0, 1, 4); save(&h, "9"); both(&mut h, "edit and commit 9");
    let p = h.root(0);
    git(&p, &["checkout", "-q", "--detach"]); both(&mut h, "detached, same commit");
    save(&h, "10"); both(&mut h, "detached commit 10");
    finish(h);
}

/// What the first named cases left out.
#[test] #[ignore]
fn rest() {
    let mut h = Hunt::new(8106);
    let p = h.root(0);
    let g = |args: &[&str]| git(&p, args);
    put(&h, "src/a.mjs", "export default 2;\n"); put(&h, "src/b.mjs", "export default 3;\n");
    put(&h, "a.test.mjs", &world::test("import v from './src/a.mjs';test('t',()=>even(v));\n"));
    put(&h, "b.test.mjs", &world::test("import v from './src/b.mjs';test('t',()=>even(v));\n"));
    put(&h, "src/far.mjs", "export default 2;\n");
    save(&h, "world"); both(&mut h, "world");
    // Both names stay and their files change places.
    g(&["mv", "src/a.mjs", "src/c.mjs"]); g(&["mv", "src/b.mjs", "src/a.mjs"]); g(&["mv", "src/c.mjs", "src/b.mjs"]);
    save(&h, "swap"); both(&mut h, "two files change places");
    // Inputs that git does not know, beside an empty commit.
    step(&mut h, "ignored input", &[(".build/out.txt", "3")]);
    step(&mut h, "ignored input back", &[(".build/out.txt", "4")]);
    step(&mut h, "new name in a listed ignored folder", &[(".build/listed/e1", "2")]);
    fs::remove_file(p.join(".build/listed/e1")).unwrap();
    save(&h, "gone"); both(&mut h, "name gone from a listed ignored folder");
    fs::remove_file(p.join(".build/d0.txt")).unwrap();
    save(&h, "gone"); both(&mut h, "ignored input gone");
    step(&mut h, "ignored input there again", &[(".build/d0.txt", "2")]);
    // An import that moves, and then the file it goes to.
    step(&mut h, "a module gets an import", &[("src/m0.mjs", "import v from './far.mjs';\nexport default v;\n")]);
    step(&mut h, "the file behind it", &[("src/far.mjs", "export default 3;\n")]);
    step(&mut h, "a test goes to another module", &[("p1.test.mjs", &world::imports(0))]);
    step(&mut h, "the file behind both", &[("src/far.mjs", "export default 4;\n")]);
    // Git forgets a file that stays, and rules outside the tree.
    g(&["rm", "-q", "--cached", "src/m2.mjs"]); g(&["commit", "-qm", "untracked"]); both(&mut h, "m2 not tracked any more");
    module(&h, 0, 2, 3); g(&["commit", "-q", "--allow-empty", "-m", "x"]); both(&mut h, "edit of the untracked m2 and an empty commit");
    fs::write(p.join(".git/info/exclude"), "src/m2.mjs\n").unwrap();
    g(&["commit", "-q", "--allow-empty", "-m", "x"]); both(&mut h, "m2 excluded outside the tree");
    module(&h, 0, 2, 2); g(&["commit", "-q", "--allow-empty", "-m", "x"]); both(&mut h, "edit of the excluded m2");
    g(&["update-index", "--skip-worktree", "src/m3.mjs"]); module(&h, 0, 3, 3);
    g(&["commit", "-q", "--allow-empty", "-m", "x"]); both(&mut h, "edit that git is told not to see");
    g(&["update-index", "--no-skip-worktree", "src/m3.mjs"]);
    // Real conflicts.
    module(&h, 0, 3, 2); g(&["add", "src/m3.mjs"]); g(&["commit", "-q", "--allow-empty", "-m", "base"]);
    g(&["checkout", "-q", "-B", "side"]); module(&h, 0, 13, 3); g(&["commit", "-qam", "side"]);
    g(&["checkout", "-q", "-B", "mine", "HEAD~1"]); module(&h, 0, 13, 4); g(&["commit", "-qam", "mine"]);
    both(&mut h, "before the conflict");
    let id = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
    let clash = |args: &[&str]| {
        let out = Command::new("git").current_dir(&p).args(id).args(args).output().unwrap();
        let names = Command::new("git").current_dir(&p).args(["diff", "--name-only", "--diff-filter=U"]).output().unwrap();
        eprintln!("CLASH {args:?} ok={} unmerged={:?}", out.status.success(), String::from_utf8_lossy(&names.stdout));
    };
    clash(&["merge", "-q", "side"]);
    after(&mut h, 0, "conflict"); 
    module(&h, 0, 13, 6); g(&["commit", "-qam", "resolved"]); both(&mut h, "resolved in one look");
    g(&["reset", "-q", "--hard", "HEAD~1"]); both(&mut h, "reset of the merge");
    clash(&["cherry-pick", "side"]);
    after(&mut h, 0, "cherry-pick conflict");
    g(&["cherry-pick", "--abort"]); g(&["commit", "-q", "--allow-empty", "-m", "x"]); both(&mut h, "aborted, and an empty commit");
    finish(h);
}

/// Reads that no key can prove: behind a link that leaves the tree, or beside it.
#[test] #[ignore]
fn outside() {
    use std::os::unix::fs::symlink;
    let mut h = Hunt::new(8107);
    let p = h.root(0);
    let out = p.parent().unwrap().join("out");
    let set = |v: usize, n: usize| {
        for f in ["rel.txt", "abs.txt", "link.txt", "hidden.txt", "stat.txt"] { world::put(&out, f, &v.to_string()); }
        world::put(&out, "v.mjs", &format!("export default {v};\n"));
        world::put(&out, "pkg/package.json", r#"{"name":"pkg","type":"module","exports":"./i.mjs"}"#);
        world::put(&out, "pkg/i.mjs", &format!("export default {v};\n"));
        let extra = out.join("dir/two");
        world::put(&out, "dir/one", "1"); 
        if v % 2 == 0 { world::put(&out, "dir/two", "1"); } else if extra.exists() { fs::remove_file(extra).unwrap(); }
        let odd = out.join("odd.flag");
        if v % 2 == 1 { fs::write(odd, "x").unwrap(); } else if odd.exists() { fs::remove_file(odd).unwrap(); }
        eprintln!("OUTSIDE v={v} n={n}");
    };
    set(2, 0);
    symlink("../out", p.join("ln")).unwrap();
    symlink(&out, p.join(".build/ln")).unwrap();
    symlink(out.join("pkg"), p.join("node_modules/pkg")).unwrap();
    let read = |f: &str| say(&format!("even(fs.readFileSync({f},'utf8'))"));
    put(&h, "o-rel.test.mjs", &read("'../out/rel.txt'"));
    put(&h, "o-abs.test.mjs", &read("process.cwd()+'/../out/abs.txt'"));
    put(&h, "o-link.test.mjs", &read("'ln/link.txt'"));
    put(&h, "o-hidden.test.mjs", &read("'.build/ln/hidden.txt'"));
    put(&h, "o-import.test.mjs", &world::test("import v from './ln/v.mjs';test('t',()=>even(v));\n"));
    put(&h, "o-pkg.test.mjs", &world::test("import v from 'pkg';test('t',()=>even(v));\n"));
    put(&h, "o-dir.test.mjs", &say("even(fs.readdirSync('ln/dir').length)"));
    put(&h, "o-absent.test.mjs", &say("if(fs.existsSync('ln/odd.flag'))throw Error('there')"));
    save(&h, "world"); both(&mut h, "world");
    step(&mut h, "empty", &[]);
    for turn in 1..=2 {
        set(3, turn); module(&h, 0, 0, 2 * turn + 2); save(&h, "x");
        both(&mut h, &format!("{turn}: outside odd, a commit with an edit"));
        set(4, turn); module(&h, 0, 0, 2 * turn + 12); save(&h, "x");
        both(&mut h, &format!("{turn}: outside even, a commit with an edit"));
        set(5, turn); save(&h, "x");
        both(&mut h, &format!("{turn}: outside odd, an empty commit"));
        set(6, turn); save(&h, "x");
        both(&mut h, &format!("{turn}: outside even, an empty commit"));
        set(7, turn); module(&h, 0, 1, 2 * turn + 2);
        both(&mut h, &format!("{turn}: outside odd, an edit and no commit"));
        save(&h, "x"); both(&mut h, &format!("{turn}: its commit"));
        set(8, turn); module(&h, 0, 1, 2 * turn + 12); save(&h, "x");
        both(&mut h, &format!("{turn}: outside even again, a commit with an edit"));
    }
    finish(h);
}
