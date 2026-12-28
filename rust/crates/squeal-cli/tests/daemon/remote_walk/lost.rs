//! #394: what `status` says while the machine of a bound pool is away.
use super::*;

/// Every open connection ends, and no new one opens.
fn lose(repo: &Repo) {
    let home = &repo.runtime;
    fs::write(
        home.join("refuse"),
        "ssh: connect to host one port 22: Connection refused",
    )
    .unwrap();
    for pid in fs::read_to_string(home.join("ssh.pids")).unwrap().lines() {
        let pid = pid.parse::<u32>().unwrap();
        // Most have ended: their number can be another process by now.
        let line = fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
        let ours = format!("HOME={}", home.join("there").display());
        if line.split(|&b| b == 0).any(|var| var == ours.as_bytes()) {
            Command::new("kill")
                .arg("-9")
                .arg(pid.to_string())
                .status()
                .unwrap();
        }
    }
}
fn status(repo: &Repo) -> String {
    bounded(repo, &["status"], Duration::from_secs(5)).stdout
}

#[test]
fn a_lost_machine_is_tried_again_and_status_says_when_and_what_helps() {
    for stack in [&["box"][..], &["box", "spare"]] {
        let (repo, gate, _path) = start_stack("not-run", stack);
        gate.open();
        let run = ["run", "--all", "--wait", "20000"];
        let pass = bounded(&repo, &run, Duration::from_secs(25));
        assert_eq!(pass.code, Some(0), "{} {}", pass.stdout, pass.stderr);
        assert!(!status(&repo).contains("by itself"));

        lose(&repo);
        let test = repo.root.join("x.test.mjs");
        let text = fs::read_to_string(&test).unwrap();
        fs::write(&test, format!("{text}\n// edited\n")).unwrap();
        let by = Instant::now() + Duration::from_secs(15);
        let said = loop {
            // Until the loss is known, the reason is only the failed call.
            let said = status(&repo);
            if said.contains("tries again by itself") || Instant::now() > by {
                break said;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        assert!(
            said.contains("; Squeal tries again by itself from 20"),
            "{said}"
        );
        assert!(
            said.contains("; Squeal calls the lost remote again by itself, or at once on `"),
            "{said}"
        );
        assert!(!said.contains("the next edit or"), "{said}");
        let stays = "this daemon stays with box: squeal stop, then squeal start looks at each pool again (box, spare)";
        assert_eq!(said.contains(stays), stack.len() > 1, "{said}");

        // "At once" is true: the pause after the loss does not hold a request.
        fs::remove_file(repo.runtime.join("refuse")).unwrap();
        let pass = bounded(&repo, &run, Duration::from_secs(25));
        assert_eq!(pass.code, Some(0), "{} {}", pass.stdout, pass.stderr);
        assert!(!status(&repo).contains("by itself"));
    }
}
