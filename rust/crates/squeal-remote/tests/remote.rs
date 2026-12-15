#[path = "remote/agent37/mod.rs"]
mod agent37;
#[path = "remote/bundle.rs"]
mod bundle;
#[path = "remote/connect.rs"]
mod connect;
#[path = "remote/pool_router/mod.rs"]
mod pool_router;
#[path = "remote/providers_core/mod.rs"]
mod providers_core;
#[path = "remote/proxmox/mod.rs"]
mod proxmox;
#[path = "remote/registry.rs"]
mod registry;
#[path = "remote/settings.rs"]
mod settings;
#[path = "remote/ssh.rs"]
mod ssh;
#[path = "remote/tree.rs"]
mod tree;

// A child owns the only writable descriptor: other tests fork in parallel.
fn script(file: &std::path::Path, body: &str) {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut child = Command::new("/bin/sh")
        .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "sh"])
        .arg(file)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "#!/bin/sh\n{body}").unwrap();
    assert!(child.wait().unwrap().success());
}

fn assert_git_retry(
    machine: &mut dyn squeal_remote::provider::RemoteMachine,
    root: &std::path::Path,
    logs: &std::sync::Mutex<Vec<String>>,
) {
    let ssh = machine.ssh().clone();
    let offline = root.join("offline");
    std::fs::write(&offline, "").unwrap();
    assert_eq!(machine.sync_git(Some(&ssh), None), Some(false));
    assert_eq!(machine.git_current(), Some(false));
    machine.wake(None).unwrap();
    assert_eq!(machine.git_current(), Some(false));
    let lines = logs.lock().unwrap();
    let warnings: Vec<_> = lines
        .iter()
        .filter(|line| line.contains("git history not brought current"))
        .collect();
    assert_eq!(warnings.len(), 2, "{lines:?}");
    for line in warnings {
        assert!(line.starts_with(&format!(
            "{}: git history not brought current: ",
            ssh.destination
        )));
        assert!(line.contains("exit code 255"), "{line}");
        assert!(!line.contains("FAKEsecret") && !line.contains("private"));
    }
    drop(lines);
    std::fs::remove_file(offline).unwrap();
    assert_eq!(machine.sync_git(Some(&ssh), None), Some(true));
    assert_eq!(machine.git_current(), Some(true));
}
#[path = "remote/lane/mod.rs"]
mod lane;
