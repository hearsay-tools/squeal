use squeal_remote::connect::*;

#[test]
fn slots_are_not_sole_trees() {
    let repo = repository_tree_dir("cache", "abc");
    assert_eq!(repo, "cache/squeal/trees/repo-ba7816bf8f01cfea");
    let slot = slot_tree_dir("cache", "abc", 2);
    assert_eq!(slot, format!("{repo}-slot-2"));
    assert!(is_slot_tree(&slot));
    assert!(!is_slot_tree(&format!("{slot}/root")));
}
#[path = "connect/prune.rs"]
mod prune;
#[path = "connect/runner.rs"]
mod runner;
use squeal_json::{JsString, Value, array, object};
use squeal_remote::{
    provider::{RemotePlaces, SshTarget},
    settings::Coverage,
};
use squeal_wire::HostRunner;
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

struct Rig {
    scratch: tempfile::TempDir,
    env: Arc<WorktreeEnv>,
    ssh: SshTarget,
    places: RemotePlaces,
}
impl Rig {
    fn new() -> Self {
        let scratch = tempfile::tempdir().unwrap();
        let p = scratch.path().canonicalize().unwrap();
        let root = p.join("project");
        let home = p.join("remote home");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&home).unwrap();
        let path = std::env::var_os("PATH").unwrap();
        let find = |cmd: &str| {
            std::env::split_paths(&path)
                .map(|p| p.join(cmd))
                .find(|x| x.is_file())
                .unwrap()
                .canonicalize()
                .unwrap()
        };
        let node = find("node");
        let env = Arc::new(
            WorktreeEnv::new(
                root,
                p.clone(),
                home.clone(),
                find("git"),
                Some(node.clone()),
                [("PATH".into(), path)].into(),
            )
            .unwrap(),
        );
        assert!(
            env.command(env.git())
                .unwrap()
                .args(["init", "-q"])
                .status()
                .unwrap()
                .success()
        );
        let ssh = SshTarget {
            destination: "build-box".into(),
            ssh: Some("/bin/sh".into()),
            args: vec![],
            ..Default::default()
        };
        let mut rig = Self {
            scratch,
            env,
            ssh,
            places: RemotePlaces {
                node: node.to_str().unwrap().into(),
                cache: ".cache".into(),
                tree: None,
            },
        };
        rig.script("exec sh -c \"$cmd\"");
        rig
    }
    fn script(&mut self, body: &str) {
        let script = self.scratch.path().join("ssh");
        let status = Command::new("/bin/sh")
            .env_clear()
            .args([
                "-c",
                r#"printf '%s' "$1" > "$2" && /bin/chmod 755 "$2""#,
                "sh",
            ])
            .arg(format!(
                "#!/bin/sh\nset -e\ncd \"$HOME\"\nfor cmd; do :; done\n{body}\n"
            ))
            .arg(&script)
            .status()
            .unwrap();
        assert!(status.success());
        self.ssh.ssh = Some(script);
    }
    fn tree(&self) -> PathBuf {
        self.env
            .home()
            .join(tree_dir(&self.places, self.env.root()))
    }
    fn launch(&self) -> Launch {
        Launch::new(
            self.env.clone(),
            self.ssh.clone(),
            self.places.clone(),
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../plugins/claude-code/dist/cli/squeal.mjs"),
            HostRunner::NodeTest,
        )
    }
    fn options(&self) -> RemoteHostOptions {
        let options = object! {"childEnv"=>object!{},"process"=>object!{
            "project"=>object!{"name"=>"unit","argv"=>array![],"env"=>object!{},"include"=>array!["*.test.mjs"]},
            "tempDir"=>"/never/here","coverage"=>true,
        }};
        RemoteHostOptions::new(
            self.launch(),
            options,
            object! {"observe"=>false,"exclude"=>array![],"excludeProjects"=>array![],"coverage"=>true,"coverageChildren"=>true,"tierSize"=>1},
        )
    }
    fn write(&self, file: &str, body: &str) {
        fs::write(self.env.root().join(file), body).unwrap();
    }
}
#[path = "connect/exec.rs"]
mod exec;
#[path = "connect/transport.rs"]
mod transport;
