//! Review probe of row 032-1326. Not for merging. Same file on base and head.
#![allow(dead_code)]
use squeal_engine::{listing::{Listing, Pass}, revision::{Content, Ledger}};
use squeal_watch::{Batch, Watch};
use squeal_worktree::WorktreeEnv;
use std::{collections::{BTreeMap, BTreeSet}, fs, io, os::unix::fs::PermissionsExt, path::{Path, PathBuf}, process::Command, time::Duration};

struct Rnd(u64);
impl Rnd {
    fn n(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17;
        ((self.0 >> 11) % n as u64) as usize
    }
    fn of<T: Clone>(&mut self, all: &[T]) -> T { all[self.n(all.len())].clone() }
}
fn sh(dir: &Path, script: &str) -> bool {
    Command::new("/bin/sh").arg("-c").arg(script).current_dir(dir).status().unwrap().success()
}
fn sysctl(key: &str, value: u64) { assert!(sh(Path::new("/"), &format!("sudo -n sysctl -qw fs.inotify.{key}={value}"))); }
fn write(p: PathBuf, s: &str) { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, s).unwrap(); }
fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64 }

struct Engine { ledger: Ledger, listing: Listing, watch: Watch }
struct Case { base: PathBuf, root: PathBuf, ctl: PathBuf, extras: Vec<String> }
impl Case {
    fn env(&self, git: PathBuf) -> WorktreeEnv {
        WorktreeEnv::new(self.root.clone(), self.base.clone(), self.base.clone(), git, None,
            [("GIT_CONFIG_NOSYSTEM".into(), "1".into()), ("PATH".into(), "/usr/bin:/bin".into())].into()).unwrap()
    }
    fn engine(&self, git: PathBuf) -> io::Result<Engine> {
        let mut ledger = Ledger::default();
        let mut listing = Listing::new(&self.env(git), Duration::from_secs(20))?;
        let ids: Vec<_> = self.extras.iter().map(|e| ledger.intern(e.as_bytes())).collect::<Result<_, _>>()?;
        listing.set_extras(&ids);
        let watch = Watch::start(&self.root, listing.watch_spec(&ledger)?, 0)?;
        Ok(Engine { ledger, listing, watch })
    }
    /// What a new engine on this disk says.
    fn cold(&self) -> BTreeMap<String, String> {
        let mut last = None;
        for _ in 0..5 {
            let mut e = self.engine("/usr/bin/git".into()).unwrap();
            let b = e.watch.drain(0).unwrap();
            match e.look(&b, 0) { Ok(()) => return e.state(), Err(x) => last = Some(x) }
        }
        panic!("cold: {last:?}")
    }
}
impl Engine {
    fn stage(&mut self, b: &Batch, t: u64) -> io::Result<Pass> { self.listing.stage(&mut self.ledger, &mut self.watch, b, t, now_ms()) }
    fn look(&mut self, b: &Batch, t: u64) -> io::Result<()> { let p = self.stage(b, t)?; self.listing.accept(&mut self.ledger, p) }
    fn state(&self) -> BTreeMap<String, String> {
        let mut all = BTreeMap::new();
        for id in self.ledger.present() {
            let name = String::from_utf8(self.ledger.paths().require(id).unwrap().to_vec()).unwrap();
            if let Content::Present(h) = self.ledger.hash(id) { all.insert(name, format!("{h:?}")); }
            else { all.insert(name, "?".into()); }
        }
        all
    }
}
fn full() -> Batch { Batch { paths: vec![], reconcile: true, lost: None } }
fn differ(a: &BTreeMap<String, String>, b: &BTreeMap<String, String>) -> Vec<String> {
    let names: BTreeSet<_> = a.keys().chain(b.keys()).collect();
    names.into_iter().filter(|n| a.get(*n) != b.get(*n)).cloned().collect()
}

fn build(base: &Path, r: &mut Rnd, sharp: bool) -> (Case, Vec<String>) {
    let root = base.join("root"); let ctl = base.join("ctl");
    for d in [&root, &ctl, &base.join("box")] { fs::create_dir_all(d).unwrap(); }
    let mut dirs: Vec<String> = vec![];
    for i in 0..r.n(3) + 2 { dirs.push(format!("t{i}")); }
    for i in 0..r.n(10) + 8 {
        let up = if r.n(2) == 0 { dirs.last().unwrap().clone() } else { r.of(&dirs) };
        if up.split('/').count() < 7 { dirs.push(format!("{up}/d{i}")); }
    }
    for d in &dirs { for f in 0..r.n(3) + 1 { write(root.join(d).join(format!("f{f}.ts")), &format!("{d} {f}")); } }
    write(root.join("top.ts"), "top");
    write(root.join(".gitignore"), "ign/\n*.log\n");
    if r.n(2) == 0 { let d = r.of(&dirs); write(root.join(d).join(".gitignore"), "*.tmp\n"); }
    for d in ["ign/x", "ign/y/z"] { write(root.join(d).join("input"), d); }
    let mut extras = vec!["missing".to_owned(), "ign/x/input".into(), "missing.log".into()];
    if !sharp { for k in 0..2 { extras.push(format!("{}/ghost{k}.ts", r.of(&dirs))); } }
    if !sharp { let d = r.of(&dirs); write(root.join(&d).join("kept.log"), "log"); extras.push(format!("{d}/kept.log")); }
    assert!(sh(&root, "git init -q . && git add . && git -c user.name=t -c user.email=t@example.org commit -qm one"));
    // Known by the ledger, and not by git: a name that git is asked about each time.
    if r.n(2) == 0 { let d = r.of(&dirs); write(root.join(d).join("untracked.ts"), "u"); }
    if r.n(3) == 0 { let d = r.of(&dirs); let _ = fs::remove_file(root.join(d).join("f0.ts")); }
    if r.n(3) == 0 {
        write(root.join("nest/in/file"), "nested"); assert!(sh(&root, "git init -q nest"));
        extras.push("nest/in/file".into());
    }
    let git = base.join("git");
    fs::write(&git, format!("#!/bin/sh\nif [ \"$1\" = check-ignore ] && [ -f {c}/armed ]; then\n rm {c}/armed\n sh {c}/before </dev/null >>{c}/log 2>&1\n /usr/bin/git \"$@\"; r=$?\n sh {c}/after </dev/null >>{c}/log 2>&1\n exit $r\nfi\nexec /usr/bin/git \"$@\"\n", c = ctl.display())).unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    (Case { base: base.to_owned(), root, ctl, extras }, dirs)
}

const KINDS: [&str; 17] = ["replace", "link", "repo", "gitfile", "back", "straddle", "straddle-link", "straddle-ignore", "exchange", "into", "gone", "edit", "new", "delete", "ignored", "ignore-file", "copy"];
/// (before, after) git answered.
fn swap(kind: &str, d: &str, other: &str, n: usize, late: bool, base: &Path) -> (String, String) {
    let away = if n % 2 == 0 { format!("{}/box/a{n}", base.display()) } else { format!("away{n}") };
    let one = match kind {
        "replace" => format!("mv -T {d} {away}; mkdir {d}; echo new{n} > {d}/f0.ts"),
        "copy" => format!("cp -a {d} {away}.c; mv -T {d} {away}; mv -T {away}.c {d}"),
        "link" => format!("mv -T {d} {away}; ln -s $(realpath {away}) {d}"),
        "repo" => format!("git init -q {d}"),
        "gitfile" => format!("echo 'gitdir: /none' > {d}/.git"),
        "back" => format!("mv -T {d} {away}; mv -T {away} {d}"),
        "exchange" => format!("mv -T {d} {away}; mv -T {other} {d}; mv -T {away} {other}"),
        "into" => format!("mv -T {d} {other}/in{n}"),
        "gone" => format!("mv -T {d} {away}"),
        "edit" => format!("echo edit{n} >> {d}/f0.ts"),
        "new" => format!("echo n > {d}/new{n}.ts"),
        "delete" => format!("rm {d}/f0.ts"),
        "ignored" => format!("mkdir -p ign/b{n}; echo x > ign/b{n}/x; rm -r ign/b{n}"),
        "ignore-file" => format!("echo 'ghost*' >> {d}/.gitignore"),
        "straddle" => return (format!("mv -T {d} {away}; mkdir {d}; echo zz > {d}/f0.ts"), format!("rm -r {d}; mv -T {away} {d}")),
        "straddle-link" => return (format!("mv -T {d} {away}; ln -s $(realpath {away}) {d}"), format!("rm {d}; mv -T {away} {d}")),
        "straddle-ignore" => return (format!("mv -T {d} {away}; mkdir -p {d}; echo '*' > {d}/.gitignore"), format!("rm -r {d}; mv -T {away} {d}")),
        "bind" => format!("mount --bind {}/box/other {d}", base.display()),
        "tmpfs" => format!("mount -t tmpfs none {d}"),
        "bind-file" => format!("mount --bind {}/box/other/f0.ts {d}/f0.ts", base.display()),
        "umount" => format!("umount {d}"),
        "straddle-bind" => return (format!("mount --bind {}/box/other {d}", base.display()), format!("umount {d}")),
        "straddle-umount" => return (format!("umount {d}"), format!("mount --bind {}/box/other {d}", base.display())),
        "bind-under" => return (format!("mount --bind {}/box/other {d}; echo via > {}/box/other/f0.ts", base.display(), base.display()), String::new()),
        _ => panic!("{kind}"),
    };
    if late { (String::new(), one) } else { (one, String::new()) }
}

fn case(mode: &str, seed: u64, force: Option<&str>, base: &Path) -> String {
    let r = &mut Rnd(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for _ in 0..8 { r.n(2); }
    let sharp = matches!(mode, "sharp" | "race");
    let (mut c, mut dirs) = build(base, r, sharp);
    let mut t = 0;
    let queue = mode.starts_with("queue");
    if queue { sysctl("max_queued_events", 48); }
    let used = || -> u64 {
        // Watches of this user, in all processes.
        let out = Command::new("/bin/sh").arg("-c").arg("cat /proc/[0-9]*/fdinfo/* 2>/dev/null | grep -c ^inotify").output().unwrap();
        String::from_utf8(out.stdout).unwrap().trim().parse().unwrap()
    };
    let room = if mode == "limit" { Some(r.n(dirs.len()) as u64 + 1) } else if mode == "limit-later" { Some(dirs.len() as u64 + 8) } else { None };
    if let Some(room) = room { sysctl("max_user_watches", used() + room); }
    let mut e = c.engine(c.base.join("git")).unwrap();
    let b = e.watch.drain(0).unwrap();
    e.look(&b, 0).unwrap();
    let mut said = String::new();
    if r.n(2) == 0 || mode == "extras" {
        // A folder made after the watch began.
        let d = format!("{}/late", r.of(&dirs));
        for s in ["", "/in", "/in/deep"] { write(c.root.join(format!("{d}{s}/f0.ts")), "late"); dirs.push(format!("{d}{s}")); }
        said += "late ";
        t += 1000;
        for k in 0..2 { if let Some(b) = e.watch.drain(t + 200 * k) { let _ = e.look(&b, t + 200 * k); } }
        t += 1000;
        e.look(&full(), t).ok();
    }
    let mounts = mode == "mount";
    if mounts { write(c.base.join("box/other/f0.ts"), "mounted"); write(c.base.join("box/other/m.ts"), "m"); }
    const MOUNTS: [&str; 7] = ["bind", "tmpfs", "bind-file", "umount", "straddle-bind", "straddle-umount", "bind-under"];
    let two = !mounts && r.n(4) == 0;
    let mut kinds = vec![];
    let (mut before, mut after) = (String::new(), String::new());
    let mut pre: Vec<String> = vec![];
    for k in 0..1 + usize::from(two) {
        let mut kind = if mounts { r.of(&MOUNTS) } else { r.of(&KINDS) };
        if let (0, Some(f)) = (k, force) { kind = *KINDS.iter().chain(MOUNTS.iter()).find(|x| **x == f).unwrap(); }
        let mut d = r.of(&dirs);
        // Not only the leaves: often something far above.
        if !sharp && r.n(3) == 0 { d = d.split('/').next().unwrap().into(); }
        if mode == "extras" && r.n(2) == 0 { d = ["ign/x", "ign/y", "ign/y/z", "ign"][r.n(4)].into(); }
        let mut other = "ign/x".to_owned();
        for _ in 0..20 { let o = r.of(&dirs); if !Path::new(&o).starts_with(&d) && !Path::new(&d).starts_with(&o) { other = o; break; } }
        if sharp {
            let deep: Vec<String> = dirs.iter().filter(|d| d.contains('/')).cloned().collect();
            d = r.of(&deep);
            if r.n(3) == 0 { d = d.split('/').take(2).collect::<Vec<_>>().join("/"); }
            other = deep.iter().find(|o| !Path::new(o).starts_with(&d) && !Path::new(&d).starts_with(o)).cloned().unwrap_or(other);
            if kind == "ignored" { kind = "back"; }
        }
        let late = r.n(4) == 0;
        if kind.contains("umount") {
            assert!(sh(&c.root, &format!("mount --bind {}/box/other {d}", c.base.display())));
            pre.push(d.clone());
            t += 1000; e.look(&full(), t).ok(); e.watch.drain(t); 
            // The watch is on what is there now.
            t += 31_000; for _ in 0..4 { if let Some(b) = e.watch.drain(t) { let _ = e.look(&b, t); } t += 300; }
        }
        let (b, a) = swap(kind, &d, &other, if sharp { 2 * (k + r.n(50)) } else { k + r.n(100) }, late, &c.base);
        before += &b; before += "\n"; after = format!("{a}\n{after}");
        kinds.push(format!("{kind}@{}{}", d.split('/').count(), if late { "L" } else { "" }));
    }
    if mode == "race" {
        let mut all = String::new();
        for k in 0..30 {
            let deep: Vec<String> = dirs.iter().filter(|d| d.contains('/')).cloned().collect();
            let (d, o) = (r.of(&deep), r.of(&deep));
            let kind = ["back", "replace", "copy", "link", "exchange", "straddle", "straddle-link", "gone", "new", "gitfile", "into"][r.n(11)];
            let (b, a) = swap(kind, &d, &o, 2 * k, false, &c.base);
            all += &format!("{b}\nsleep 0.0{}\n{a}\nsleep 0.0{}\n", r.n(3), r.n(3));
            // Put back what is gone, so that there is something to swap.
            if matches!(kind, "gone" | "link") && r.n(2) == 0 { all += &format!("rm -f {d}; mkdir -p {d}; echo again{k} > {d}/f0.ts\n"); }
        }
        fs::write(c.ctl.join("all"), all).unwrap();
        let mut child = Command::new("/bin/sh").arg(c.ctl.join("all")).current_dir(&c.root).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        let (mut ok, mut no, mut hard) = (0, 0, 0);
        //HEAD squeal_watch::RV.with(|x| x.set([0; 4]));
        while child.try_wait().unwrap().is_none() {
            t += 200;
            let b = e.watch.drain(t).unwrap_or(full());
            match e.look(&b, t) { Ok(()) => ok += 1, Err(x) if x.kind() == io::ErrorKind::WouldBlock => no += 1, Err(_) => hard += 1 }
        }
        let mut stood = String::new();
        let _ = &mut stood;
        //HEAD let x = squeal_watch::RV.with(|x| x.get()); stood = format!(" none={} some={} stood={} not={}", x[0], x[1], x[2], x[3]);
        // All is quiet: what the events told has to be enough, no look at everything for its own sake.
        let mut wrong = 0; let mut last = None;
        for _ in 0..12 { t += 300; if let Some(b) = e.watch.drain(t) { let full = b.reconcile; match e.look(&b, t) { Ok(()) => last = Some(full), Err(_) => wrong += 1 } } }
        let cold = c.cold();
        let end = differ(&e.state(), &cold);
        t += 31_000; for _ in 0..4 { if let Some(b) = e.watch.drain(t) { let _ = e.look(&b, t); } t += 300; }
        return format!("ROW race {seed} asked=true first=ok looks={} accept=[] end={end:?} last={:?} ok={ok} refused={no} hard={hard} later={wrong} lastfull={last:?} errors=[]{stood}", ok + no + hard, differ(&e.state(), &cold));
    }
    if mode == "limit-later" { before = format!("mkdir -p {0}/m/1/2/3/4 {0}/m/5/6/7/8 {0}/n/1/2/3/4\n{before}", dirs[0]); }
    let flood = format!("i=0; while [ $i -lt 60 ]; do echo a >> {0}/f0.ts; echo b >> top.ts; i=$((i+1)); done\n", dirs[0]);
    if mode == "queue-during" { before = format!("{flood}{before}"); }
    if mode == "queue-after" { after = format!("{after}{flood}"); }
    fs::write(c.ctl.join("before"), &before).unwrap(); fs::write(c.ctl.join("after"), &after).unwrap();
    if matches!(mode, "queue-before" | "queue-drained") { sh(&c.root, &flood); }
    let mut batch = full();
    if mode == "queue-drained" { t += 1000; batch = e.watch.drain(t).unwrap(); said += &format!("lost={} rearm={} ", batch.lost.is_some(), e.watch.needs_rearm()); }
    if mode == "extras" {
        for x in ["ign/y/z/input", "ign/y/none"] { c.extras.push(x.into()); }
        if r.n(2) == 0 { c.extras.push(format!("{}/ghost9.ts", r.of(&dirs))); }
        let ids: Vec<_> = c.extras.iter().map(|x| e.ledger.intern(x.as_bytes()).unwrap()).collect();
        e.listing.set_extras(&ids);
        let spec = e.listing.watch_spec(&e.ledger).unwrap(); e.watch.update(spec).unwrap();
        if r.n(2) == 0 { t += 1000; batch = e.watch.drain(t).unwrap(); }
    }
    fs::write(c.ctl.join("armed"), "").unwrap();
    //HEAD squeal_watch::RV.with(|x| x.set([0; 4]));
    let mut looks = 0; let mut errors = vec![]; let mut first = "ok";
    t += 100;
    loop {
        looks += 1;
        let done = e.look(&batch, t);
        match done {
            Ok(()) => break,
            Err(x) if x.kind() == io::ErrorKind::WouldBlock => { if looks == 1 { first = "refused"; } }
            Err(x) => { if looks == 1 { first = "error"; } errors.push(format!("{x}").replace(base.to_str().unwrap(), "").replace(' ', "_")); }
        }
        if looks == 12 { errors.push("GAVE_UP".into()); break; }
        t += 500; batch = e.watch.drain(t).unwrap_or(full()); batch.reconcile = true;
    }
    let asked = !c.ctl.join("armed").exists();
    let mut stood = String::new();
    let _ = &mut stood;
    //HEAD let x = squeal_watch::RV.with(|x| x.get()); stood = format!(" none={} some={} stood={} not={}", x[0], x[1], x[2], x[3]);
    let cold = c.cold();
    let at_accept = differ(&e.state(), &cold);
    let mut more = 0;
    for _ in 0..12 { t += 300; if let Some(b) = e.watch.drain(t) { more += 1; if let Err(x) = e.look(&b, t) { if x.kind() != io::ErrorKind::WouldBlock { errors.push(format!("{x}").replace(base.to_str().unwrap(), "").replace(' ', "_")); } } } }
    let at_end = differ(&e.state(), &cold);
    // The regular look, 30 s later.
    t += 31_000; for _ in 0..4 { if let Some(b) = e.watch.drain(t) { let _ = e.look(&b, t); } t += 300; }
    let at_last = differ(&e.state(), &cold);
    let limited = e.watch.limit().is_some();
    drop(e);
    if mounts { sh(&c.root, "for i in 1 2 3; do awk -v r=\"$PWD/\" 'index($5,r)==1{print $5}' /proc/self/mountinfo | sort -r | while read m; do umount -l \"$m\"; done; done"); }
    format!("ROW {mode} {seed} {}{} asked={asked} first={first} looks={looks} more={more} accept={at_accept:?} end={at_end:?} last={at_last:?} limited={limited} errors={errors:?}{stood}", said, kinds.join("+"))
}

#[test]
fn rv1326() {
    let get = |k: &str| std::env::var(k).unwrap();
    let (mode, from, to) = (get("RV_MODE"), get("RV_FROM").parse::<u64>().unwrap(), get("RV_TO").parse::<u64>().unwrap());
    let area = PathBuf::from(get("RV_AREA"));
    let queue = fs::read_to_string("/proc/sys/fs/inotify/max_queued_events").unwrap().trim().parse().unwrap();
    let watches = fs::read_to_string("/proc/sys/fs/inotify/max_user_watches").unwrap().trim().parse().unwrap();
    for seed in from..to {
        let base = area.join(format!("{mode}{seed}"));
        fs::create_dir_all(&base).unwrap();
        let (b2, m2) = (base.clone(), mode.clone());
        let done = std::thread::spawn(move || case(&m2, seed, None, &b2)).join();
        if mode.starts_with("queue") { sysctl("max_queued_events", queue); }
        if mode.starts_with("limit") { sysctl("max_user_watches", watches); }
        match done { Ok(row) => println!("{row}"), Err(_) => println!("ROW {mode} {seed} PANIC") }
        fs::remove_dir_all(&base).unwrap();
    }
}
