//! 032-713: after the folder with the socket was deleted during a run, the
//! runner makes the path again with the mode of its umask. The next start and
//! hook make it private again, as stable does (`repairablePrivateDir`).
use super::{
    unreachable::{Bed, mode, test, until},
    *,
};
use std::{env, os::unix::fs::PermissionsExt, path::Path, thread};

const OWN_TMP: &str = "SQUEAL_TEST_OWN_TMP";

/// Without `XDG_RUNTIME_DIR` the folder is `/tmp/squeal-<uid>`, which living
/// daemons of this user need. So the test `name` runs again with a `/tmp` of
/// its own. True: this is that run.
fn in_own_tmp(name: &str) -> bool {
    if env::var_os(OWN_TMP).is_some() {
        return true;
    }
    let inside = |args: &[&str]| {
        let mount = "mount -t tmpfs -o mode=1777 tmpfs /tmp && exec \"$0\" \"$@\"";
        let mut cmd = Command::new("unshare");
        cmd.args(["--user", "--map-root-user", "--mount"])
            .args(["/bin/sh", "-c", mount])
            .args(args)
            .env(OWN_TMP, "1");
        cmd.output()
    };
    if !inside(&["true"]).is_ok_and(|out| out.status.success()) {
        eprintln!("not tested: this host allows no user namespace");
        return false;
    }
    let exe = env::current_exe().unwrap();
    let name = format!("lifecycle::remade::{name}");
    let out = inside(&[exe.to_str().unwrap(), "--exact", &name, "--nocapture"]).unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    let good = out.status.success() && said.contains("1 passed");
    assert!(good, "{said}\n{}", String::from_utf8_lossy(&out.stderr));
    false
}

fn bits(path: &Path) -> u32 {
    path.metadata().unwrap().permissions().mode() & 0o7777
}

/// A run that makes its temporary folder again when that is gone.
fn remakes(ms: u32) -> String {
    let test = test(ms).replace("w(tmpdir()+'/file','')", "m(tmpdir(),{recursive:true})");
    test.replace("writeFileSync as w", "mkdirSync as m")
}

fn starts_when_the_runner_made_the_folder_again(runtime: bool) {
    for umask in ["022", "002"] {
        let bed = Bed::of(&remakes(0), runtime, umask);
        bed.passes();
        let runs = bed.runs();
        fs::write(bed.r.root.join("x.test.mjs"), remakes(1000)).unwrap();
        until(|| bed.runs() > runs);
        let folder = bed.folder();
        // The parent goes too, when it is not `/tmp`.
        let gone = if runtime { &bed.runtime } else { &folder };
        fs::remove_dir_all(gone).unwrap();
        until(|| folder.exists());
        let open = if umask == "022" { 0o755 } else { 0o775 };
        assert_eq!((bits(gone), bits(&folder)), (open, open));
        bed.starts();
        assert_eq!(bits(&folder), 0o700);
        let new = bed.daemon();
        until(|| bed.runs() == runs + 2);
        bed.passes();
        bed.starts();
        assert_eq!((bed.daemon(), bed.runs()), (new, runs + 2));
    }
}

#[test]
fn starts_when_the_runner_made_the_runtime_folder_again() {
    starts_when_the_runner_made_the_folder_again(true);
}
#[test]
fn starts_when_the_runner_made_the_folder_in_tmp_again() {
    if in_own_tmp("starts_when_the_runner_made_the_folder_in_tmp_again") {
        starts_when_the_runner_made_the_folder_again(false);
    }
}

/// A daemon that started without a usable runtime folder is below `/tmp`.
/// Clients look in the runtime folder as soon as there is one. (A build for
/// tests refuses a missing folder, so this one is open to all at first.)
#[test]
fn a_daemon_below_tmp_makes_way_when_there_is_a_runtime_folder() {
    if !in_own_tmp("a_daemon_below_tmp_makes_way_when_there_is_a_runtime_folder") {
        return;
    }
    for ms in [0, 700, 9000] {
        let bed = Bed::of(&test(0), true, "022");
        assert!(bed.cli().arg("stop").status().unwrap().success());
        mode(&bed.runtime, 0o777);
        bed.starts();
        let in_tmp = PathBuf::from("/tmp/squeal-0").join(format!("squeal-{}.sock", bed.clone_id()));
        assert!(in_tmp.exists());
        bed.passes();
        let runs = bed.runs();
        if ms > 0 {
            fs::write(bed.r.root.join("x.test.mjs"), test(ms)).unwrap();
            until(|| bed.runs() > runs);
        }
        mode(&bed.runtime, 0o700);
        bed.starts();
        assert!(!in_tmp.exists());
        let new = bed.daemon();
        bed.passes();
        if ms == 0 {
            assert_eq!(bed.runs(), runs, "a saved result was lost");
        }
        // It is where it belongs: no further change.
        thread::sleep(Duration::from_secs(8));
        assert_eq!(bed.daemon(), new);
        assert!(!bed.log().contains("ended with an error"), "{}", bed.log());
        fs::write(bed.r.root.join("x.test.mjs"), "throw 1").unwrap();
        until(|| bed.tool_call().contains("x.test.mjs"));
    }
}

/// Others can write in the folder, so they may have put something in.
#[test]
fn a_folder_in_tmp_that_others_can_write_is_refused() {
    if !in_own_tmp("a_folder_in_tmp_that_others_can_write_is_refused") {
        return;
    }
    let bed = Bed::of(&test(0), false, "022");
    assert!(bed.cli().arg("stop").status().unwrap().success());
    let folder = bed.folder();
    let link = Path::new("/tmp/aside");
    let refused = || {
        let out = bed.cli().arg("start").output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        let want = format!("unsafe clone layout: {}", folder.display());
        assert!(!out.status.success() && said.contains(&want), "{out:?}");
    };
    for open in [0o777, 0o757, 0o1777] {
        mode(&folder, open);
        refused();
        assert_eq!(bits(&folder), open);
    }
    mode(&folder, 0o755);
    fs::rename(&folder, link).unwrap();
    std::os::unix::fs::symlink(link, &folder).unwrap();
    refused();
    assert_eq!(bits(link), 0o755);
    fs::remove_file(&folder).unwrap();
    fs::rename(link, &folder).unwrap();
    thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| bed.starts());
        }
    });
    assert_eq!(bits(&folder), 0o700);
}
