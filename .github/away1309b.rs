#[test]
fn remote_walk_1309b() {
    // Name, does the store have the mark, what the read has to find.
    for (case, marked, find) in [
        ("control", false, "extra"),
        ("control-pass", false, "item"),
        ("guest-file-stays", false, "extra"),
        ("guest-file-gone", false, "extra"),
        ("guest-dir-stays", false, "extra"),
        ("guest-dir-gone", false, "extra"),
        ("guest-ignored-stays", false, "extra.out"),
        ("guest-ignored-gone", false, "extra.out"),
        ("guest-link-gone", false, "extra"),
        ("only-here", false, "empty"),
        ("here-file-gone", false, "extra"),
        ("here-dir-gone", false, "extra"),
        ("here-file-stays", false, "extra"),
        ("here-ignored-stays", false, "extra.out"),
        ("here-dir-stays", false, "extra"),
        ("here-removed", false, "item"),
        ("early-here-gone", false, "extra"),
        ("early-here-dir-gone", false, "extra"),
        ("guest-file-stays", true, "extra"),
        ("guest-file-gone", true, "extra"),
        ("guest-dir-gone", true, "extra"),
        ("guest-ignored-gone", true, "extra.out"),
    ] {
        let done = std::panic::catch_unwind(|| {
        let t = Scratch::new("guest-walk");
        let body = r#"
const base='HOMEHERE/';const wait=async n=>{while(fs.existsSync(base+n))await new Promise(r=>setTimeout(r,5))};
fs.writeFileSync(base+'at.new',process.cwd());fs.renameSync(base+'at.new',base+'at');await wait('pre');
const has=fs.readdirSync('src',{recursive:true}).some(n=>n.split('/').includes('FIND'));
fs.appendFileSync(base+'saw',has?'Y':'N');await wait('post');
if(!has)throw Error('missing');"#
            .replace("HOMEHERE", t.0.to_str().unwrap())
            .replace("FIND", find);
        scratch::project(&t, "*.out\n", &["src/inner/item", "src/inner/other"], &["src/cache/kept.out"], &body);
        fs::create_dir(t.0.join("repo/src/empty")).unwrap();
        let trees = if marked { array!["src"] } else { array![] };
        let held = object! {"testFile"=>object!{"project"=>"","path"=>"a.test.mjs"},"paths"=>array![],"directories"=>array!["src","src/cache","src/empty","src/inner"],"recursive"=>trees};
        let seed = Seed { observed: Some(object! {"observed"=>array![held]}), ..Seed::default() };
        let mut e = remote::loopback_with(&t, "vitest", "remote", seed);
        for g in ["pre", "post"] { fs::write(t.0.join(g), "").unwrap(); }
        let here = t.0.join("repo/src/inner");
        let kind = |c: &str| c.contains("dir");
        let make = |p: &std::path::Path| {
            if kind(case) { fs::create_dir(p).unwrap() }
            else if case.contains("link") { std::os::unix::fs::symlink("item", p).unwrap() }
            else { fs::write(p, "x").unwrap() }
        };
        let drop_it = |p: &std::path::Path| if kind(case) { fs::remove_dir(p).unwrap() } else { fs::remove_file(p).unwrap() };
        let at = t.0.join("at");
        let early = case.starts_with("early");
        if early {
            until_in(24, || { assert!(pump(&mut e, 0).is_none()); e.status().files.first().is_some_and(|f| !f.key.is_empty()) });
            assert!(!at.exists());
            make(&here.join(find));
        }
        until_in(24, || { let b = pump(&mut e, 0); assert!(b.is_none(), "{b:?}"); at.exists() });
        let guest = PathBuf::from(fs::read_to_string(&at).unwrap());
        assert!(guest.starts_with(t.0.join("there")), "{guest:?}");
        let there = guest.join("src/inner");
        let key = e.status().files[0].key.clone();
        if case.starts_with("guest") { make(&there.join(find)); }
        if case == "here-removed" { fs::remove_file(here.join("item")).unwrap(); }
        if case.starts_with("here") && !case.ends_with("removed") { make(&here.join(find)); }
        fs::remove_file(t.0.join("pre")).unwrap();
        until_in(24, || { let b = pump(&mut e, 0); assert!(b.is_none(), "{b:?}"); t.0.join("saw").exists() });
        if case.starts_with("guest") && case.ends_with("gone") { drop_it(&there.join(find)); }
        if case.contains("here") && case.ends_with("gone") { drop_it(&here.join(find)); }
        fs::remove_file(t.0.join("post")).unwrap();
        let mut runs = vec![];
        let mut kept = None;
        for _ in 0..5 {
            let mut batch = None;
            until_in(24, || { batch = pump(&mut e, 0); batch.is_some() });
            let batch = batch.unwrap();
            let f = &batch.files[0];
            let s = &e.status().files[0];
            runs.push(format!("{:?}/{:?}", f.decision, f.remote));
            if f.decision == Decision::Accepted && s.current {
                kept = Some(!f.states.iter().any(|r| r.outcome == Outcome::Fail));
                break;
            }
            if s.phase == Some(Phase::Unknown) { break; }
        }
        let same = e.status().files[0].key == key;
        // Any later change of mind.
        let from = Instant::now();
        while from.elapsed() < Duration::from_millis(1500) { if let Some(b) = pump(&mut e, 0) { runs.push(format!("LATER {:?}", b.files[0].decision)); } std::thread::sleep(Duration::from_millis(4)); }
        let current = e.status().files[0].current;
        let saw = fs::read_to_string(t.0.join("saw")).unwrap();
        e.shutdown().unwrap();
        let out = Command::new(std::env::var_os("SQUEAL_NODE").unwrap()).args(["node_modules/vitest/vitest.mjs", "run", "a.test.mjs"]).current_dir(t.0.join("repo")).output().unwrap();
        let fresh = out.status.success();
        let after = fs::read_to_string(t.0.join("saw")).unwrap();
        assert_eq!(after, format!("{saw}{}", if fresh { 'Y' } else { 'N' }));
        let word = match kept { Some(k) if current => if k == fresh { "MATCH" } else { "WRONG" }, _ => "WITHHELD" };
        println!("\nROW {case} marked={marked} saw={saw} runs={runs:?} current={current} same_key={same} saved_pass={kept:?} fresh_pass={fresh} {word}");
        });
        if done.is_err() { println!("\nROW {case} marked={marked} PROBE-ERROR"); }
    }
}
