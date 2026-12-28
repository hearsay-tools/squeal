#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn review_disk_model() {
    use crate::listing::views::{OBSERVATIONS, REUSED, look};
    use std::os::unix::fs::PermissionsExt;
    use std::time::{SystemTime, UNIX_EPOCH};
    let mut t = Tree::new("review-model", "*.ignored\n", &["src/input"]);
    let root = t.root();
    for i in 0..16 {
        put(&root, &format!("d{i}/input"));
        t.listing.name(&mut t.ledger, &format!("d{i}/")).unwrap();
    }
    let mut seed = 0xa57ac395086b1234_u64;
    let mut ops = [0_u64; 16];
    let mut actual = [0_u64;16];
    let mut looks = 0;
    let mut reused = 0;
    let mut reads = 0;
    let mut oracle = 0;
    let mut errors = 0;
    let mut mounts = 0;
    let mut check = |t: &mut Tree, clock: i64, lost: bool| {
        let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64 + clock;
        let batch = Batch { paths: vec![], reconcile: true, lost: lost.then_some(squeal_watch::Loss::Dropped) };
        let before = OBSERVATIONS.get();
        let kept = REUSED.get();
        match t.listing.stage(&mut t.ledger, &mut t.watch, &batch, looks, at) {
            Ok(pass) => { t.listing.accept(&mut t.ledger, pass).unwrap(); }
            Err(e) if matches!(e.kind(), io::ErrorKind::PermissionDenied | io::ErrorKind::WouldBlock) || e.to_string().contains("Permission denied") => {
                errors += 1;
                if errors < 4 { eprintln!("MODEL expected refused pass: {e}"); }
                return;
            }
            Err(e) => panic!("model look {looks}: {e}"),
        }
        reads += OBSERVATIONS.get() - before;
        reused += REUSED.get() - kept;
        let r = Root::open(&t.root()).unwrap();
        for (dir, observed) in &t.listing.views {
            let name = crate::listing::views::bare(&t.ledger, *dir).unwrap();
            let (full, _) = look(&r, name).unwrap();
            oracle += 1;
            assert!(observed.as_ref().is_some_and(|got| *got == full), "MODEL mismatched full read at look {looks} path {name}");
        }
        looks += 1;
        if looks % 1000 == 0 { eprintln!("MODEL progress looks={looks} reused={reused} read={reads} oracle={oracle}"); }
    };
    for step in 0..20_000 {
        seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
        let which = ((seed >> 12) % 16) as usize;
        let dir = root.join(format!("d{which}"));
        let p = dir.join(format!("n{}", (seed >> 24) % 12));
        let op = (seed % 16) as usize;
        ops[op] += 1;
        match op {
            0 => { if fs::write(&p, b"a").is_ok() { actual[op]+=1; } },
            1 => { if p.is_file() || p.is_symlink() { fs::remove_file(&p).unwrap(); actual[op]+=1; } else if p.is_dir() { fs::remove_dir_all(&p).unwrap(); actual[op]+=1; } }
            2 => { if p.exists() { let q = dir.join(format!("renamed{}", seed % 7)); if !q.exists() { fs::rename(&p, q).unwrap(); actual[op]+=1; } } }
            3 => { let q = dir.join("kind"); if q.is_dir() { fs::remove_dir(&q).unwrap(); fs::write(q, "file").unwrap(); } else { let _ = fs::remove_file(&q); fs::create_dir(q).unwrap(); } }
            4 => { let q = dir.join("link"); if q.is_symlink() { fs::remove_file(q).unwrap(); } else { std::os::unix::fs::symlink("input", q).unwrap(); } }
            5 => { let q = dir.join(format!("n{}.ignored", seed % 7)); if q.exists() { fs::remove_file(q).unwrap(); } else { fs::write(q, "ignored").unwrap(); } }
            6 => { let q = dir.join("transient"); fs::write(&q, "tick").unwrap(); fs::remove_file(q).unwrap(); }
            7 => { let away = t.dir.join("away"); fs::rename(&dir, &away).unwrap(); fs::rename(away, &dir).unwrap(); }
            8 => { let away = t.dir.join("away"); fs::rename(&dir, &away).unwrap(); fs::create_dir(&dir).unwrap(); fs::write(dir.join("input"), "fresh").unwrap(); fs::remove_dir_all(away).unwrap(); }
            9 => { let marker = dir.join(".git"); if marker.exists() { fs::remove_dir_all(marker).unwrap(); } else { git(&dir, &["init", "-q"]); } }
            10 => { fs::set_permissions(&dir, fs::Permissions::from_mode(0)).unwrap(); check(&mut t, 0, false); fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap(); }
            11 => { fs::create_dir_all(dir.join("empty")).unwrap(); }
            _ => check(&mut t, if op == 14 { -5_000 } else if op == 15 { 5_000 } else { 0 }, op == 13),
        }
        if step % 11 == 0 { check(&mut t, 0, false); }
        if step % 2500 == 0 {
            std::thread::sleep(Duration::from_millis(2100));
            for _ in 0..5 { check(&mut t, 0, false); }
            for ms in [0, 10, 100] { std::thread::sleep(Duration::from_millis(ms)); check(&mut t, 0, false); }
            // Same-device bind and other-device tmpfs both get real name changes.
            let target = root.join("d0");
            let bind = t.dir.join("bind");
            if !bind.exists() { fs::create_dir(&bind).unwrap(); fs::write(bind.join("input"), "bind").unwrap(); fs::write(bind.join("mounted"), "yes").unwrap(); }
            for kind in ["bind", "tmpfs"] {
                let mut cmd = Command::new("sudo");
                cmd.arg("mount");
                if kind == "bind" { cmd.arg("--bind").arg(&bind); } else { cmd.args(["-t", "tmpfs", "-o", "mode=0777", "tmpfs"]); }
                let out = cmd.arg(&target).output().unwrap();
                assert!(out.status.success(), "mount unavailable: {out:?}");
                if kind == "tmpfs" { fs::write(target.join("input"), "tmpfs").unwrap(); fs::write(target.join("mounted"), "yes").unwrap(); }
                check(&mut t, 0, false);
                assert!(Command::new("sudo").arg("umount").arg(&target).status().unwrap().success());
                check(&mut t, 0, false);
                mounts += 1;
            }
        }
    }
    check(&mut t, 0, false);
    drop(check);
    eprintln!("MODEL FINAL steps=20000 looks={looks} reused={reused} read={reads} oracle={oracle} refused={errors} mounts={mounts} ops={ops:?} actual_create_remove_rename={actual:?}");
    assert!(reused > 0, "zero reuse proves nothing");
}
