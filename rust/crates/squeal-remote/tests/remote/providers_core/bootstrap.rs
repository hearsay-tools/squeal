use super::scratch;
use squeal_remote::{provider::SshTarget, providers::bootstrap::*};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, sync::atomic::AtomicBool};
pub(super) fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}
pub(super) fn target(path: &Path) -> SshTarget {
    let ssh = path.join("fake-ssh");
    script(
        &ssh,
        r#"cd "$HOME" || exit 1
for last do :; done
exec /bin/sh -c "$last""#,
    );
    SshTarget {
        destination: "user@guest".into(),
        ssh: Some(ssh),
        ..Default::default()
    }
}
#[test]
fn node_bootstrap_preserves_existing_marker_and_adds_path_once() {
    let tmp = tempfile::tempdir().unwrap();
    let env = scratch(tmp.path());
    let dest = target(tmp.path());
    let binary = tmp.path().join(".local/node-v24.0.0/bin/node");
    script(&binary, "echo v24.0.0");
    fs::write(tmp.path().join(".profile"), "# squeal-agent37\n").unwrap();
    for _ in 0..2 {
        assert_eq!(
            ensure_node(&env, &dest, "node-missing", "v24.0.0", 5000, None).unwrap(),
            binary.to_str().unwrap()
        );
    }
    assert_eq!(
        fs::read_to_string(tmp.path().join(".profile")).unwrap(),
        "# squeal-agent37\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join(".bashrc")).unwrap(),
        "export PATH=\"$HOME/.local/bin:$PATH\" # squeal-node\n"
    );
    script(&binary, "echo libatomic >&2; exit 127");
    assert!(
        ensure_node(&env, &dest, "node-missing", "v24.0.0", 5000, None)
            .unwrap_err()
            .to_string()
            .contains("has no libatomic.so.1")
    );
}
#[test]
fn ready_retries_with_connect_timeout_before_user_options() {
    let tmp = tempfile::tempdir().unwrap();
    let env = scratch(tmp.path());
    let mut dest = target(tmp.path());
    dest.args = vec!["-i".into(), "key".into()];
    script(
        dest.ssh.as_ref().unwrap(),
        r#"echo "$*" >> attempts
if [ ! -e gate ]; then touch gate; exit 255; fi"#,
    );
    wait_for_ssh(
        &env,
        &dest,
        SshReadyOptions {
            deadline_ms: 3000,
            pause_ms: 10,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(tmp.path().join("attempts")).unwrap(),
        "-T -o BatchMode=yes -o ConnectTimeout=5 -i key user@guest true\n".repeat(2)
    );
}
#[test]
fn expiry_preserves_last_real_diagnostic_and_abort_wins() {
    let tmp = tempfile::tempdir().unwrap();
    let env = scratch(tmp.path());
    let dest = target(tmp.path());
    script(
        dest.ssh.as_ref().unwrap(),
        r#"if [ -e gate ]; then exec sleep 15; fi
touch gate; echo refused >&2; exit 255"#,
    );
    let err = wait_for_ssh(
        &env,
        &dest,
        SshReadyOptions {
            deadline_ms: 500,
            pause_ms: 1000,
            ..Default::default()
        },
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("(2 attempts): refused"), "{err}");
    let stop = AtomicBool::new(true);
    assert!(
        wait_for_ssh(
            &env,
            &dest,
            SshReadyOptions {
                cancelled: Some(&stop),
                ..Default::default()
            }
        )
        .unwrap_err()
        .is::<BootstrapAborted>()
    );
}
#[test]
fn missing_download_or_git_tool_names_the_image_fix() {
    let tmp = tempfile::tempdir().unwrap();
    let env = scratch(tmp.path());
    let mut dest = target(tmp.path());
    std::os::unix::fs::symlink("/bin/sh", tmp.path().join("sh")).unwrap();
    let mut vars = env.vars().clone();
    vars.insert("PATH".into(), tmp.path().into());
    dest.env = Some(vars);
    let err = ensure_node(&env, &dest, "absent", "v24.0.0", 5000, None)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("has no curl") && err.contains("image or template"),
        "{err}"
    );
    let err = remote_git_state(&env, &dest, "tree", BOOTSTRAP_DEADLINES, None)
        .unwrap_err()
        .to_string();
    assert!(err.contains("has no git"), "{err}");
}
