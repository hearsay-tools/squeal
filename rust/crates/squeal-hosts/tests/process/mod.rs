mod command;
mod group;
mod pool;

use squeal_hosts::identity::NativeIdentity;
use squeal_hosts::process::split::{COMMAND_LINE_PATH_BYTES, command_line_bytes, split_batches};
use squeal_keys::environment::{KEY_FORMAT_VERSION, RunnerEnvironment, environment_record};

#[test]
fn native_identity_enters_the_existing_key_format() {
    let id = NativeIdentity::current();
    let core = id.core_environment("none", vec![("CI".into(), "".into())]);
    let record = environment_record(
        &core,
        &RunnerEnvironment::default(),
        |_| None,
        true,
        KEY_FORMAT_VERSION,
    )
    .unwrap();
    let d = record.descriptor;
    let host = id.in_process_host();
    assert_eq!(host.pid, i64::from(std::process::id()));
    assert_eq!(host.node_version, "native");
    assert_eq!(host.platform, d.platform.as_str());
    assert_eq!(host.arch, d.arch.as_str());
    assert_eq!(d.node_version, "native");
    assert_eq!(
        d.platform,
        if cfg!(target_os = "macos") {
            "darwin"
        } else {
            "linux"
        }
    );
    assert_eq!(
        d.arch,
        if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "x64"
        }
    );
    assert_eq!(d.env_names, ["CI"]);
    assert_eq!(d.installed_dependencies, "none");
}

#[test]
fn byte_bound_counts_formatted_utf8_and_separator() {
    assert_eq!(COMMAND_LINE_PATH_BYTES, 16384);
    assert_eq!(command_line_bytes("🎉"), 5);
    let split = |n| split_batches([n, 1], 10, |_| false, |n| format!("é{}", "a".repeat(*n)));
    assert_eq!(split(16377), [vec![16377, 1]]);
    assert_eq!(split(16378), [vec![16378], vec![1]]);
    assert_eq!(split(16384), [vec![16384], vec![1]]);
}

#[test]
fn alone_emits_immediately_without_flushing_the_open_batch_like_split_tier() {
    let split = |size| split_batches(0..5, size, |&i| i == 1, |i| i.to_string());
    assert_eq!(split(2), [vec![1], vec![0, 2], vec![3, 4]]);
    assert_eq!(split(0), [vec![0], vec![1], vec![2], vec![3], vec![4]]);
}

use squeal_hosts::process::group::GroupProcessOptions;
use squeal_worktree::WorktreeEnv;
use std::path::Path;

fn worktree(root: &Path) -> WorktreeEnv {
    WorktreeEnv::new(
        root.into(),
        root.join("scratch"),
        root.into(),
        "/usr/bin/git".into(),
        None,
        [("PATH".into(), root.as_os_str().to_owned())].into(),
    )
    .unwrap()
}

fn shell(root: &Path, script: &str) -> GroupProcessOptions {
    let mut options = GroupProcessOptions::new(
        &worktree(root),
        "/bin/sh",
        root.join("out"),
        root.join("err"),
    );
    options.args = vec!["-c".into(), script.into()];
    options
}

#[test]
fn nice_is_set_per_worktree_from_settled_policy() {
    use squeal_hosts::process::runner_nice;
    use squeal_policy::{ConfigFile, LoadedPolicy};
    let config = squeal_json::parse(r#"{"runner":{"nice":0.0}}"#).unwrap();
    let explicit = LoadedPolicy::of(&ConfigFile::Object(config.as_object().unwrap().clone()));
    assert_eq!(runner_nice(&explicit), 0);
    assert_eq!(runner_nice(&LoadedPolicy::defaults()), 10);
}
