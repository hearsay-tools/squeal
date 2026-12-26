use squeal_hosts::container::{ContainerOptions, ContainerRunner};
use squeal_json::{object, to_string};
use squeal_worktree::WorktreeEnv;
use std::{ffi::OsStr, fs, os::unix::fs::PermissionsExt, path::Path};

pub struct Fixture {
    _dir: tempfile::TempDir,
    pub env: WorktreeEnv,
}

impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        for path in [
            "bin",
            "cache",
            "bundle",
            "logs",
            "scratch",
            "user/squeal",
            "git/worktrees/here",
        ] {
            fs::create_dir_all(root.join(path)).unwrap();
        }
        let env = WorktreeEnv::new(
            root.clone(),
            root.join("scratch"),
            root.clone(),
            "/usr/bin/git".into(),
            None,
            [
                ("PATH".into(), root.join("bin").into()),
                ("XDG_CONFIG_HOME".into(), root.join("user").into()),
                ("PRIVATE".into(), "not-passed".into()),
            ]
            .into(),
        )
        .unwrap();
        let docker = root.join("bin/docker");
        fs::write(&docker, include_str!("docker.sh")).unwrap();
        fs::write(root.join("payload.sh"), include_str!("payload.sh")).unwrap();
        fs::set_permissions(&docker, fs::Permissions::from_mode(0o755)).unwrap();
        let f = Self { _dir: dir, env };
        // What is installed, as it was when it was asked.
        f.executable(
            "bin/dpkg-query",
            "#!/bin/sh\nmore=''; [ ! -f installed ] || more=$(/bin/cat installed)\n\
             if [ -f late ]; then /bin/rm late; /bin/sleep 3; fi\n\
             printf 'z=2\\na=1\\n%s\\n' \"$more\"\n",
        );
        assert!(
            std::env::split_paths(&f.env.vars()[OsStr::new("PATH")])
                .all(|dir| !dir.join("node").exists())
        );
        f.policy("demo", "dev");
        f
    }
    pub fn root(&self) -> &Path {
        self.env.root()
    }
    pub fn write(&self, file: &str, text: &str) {
        fs::write(self.root().join(file), text).unwrap()
    }
    pub fn executable(&self, file: &str, body: &str) {
        self.write(file, body);
        fs::set_permissions(self.root().join(file), fs::Permissions::from_mode(0o755)).unwrap();
    }
    pub fn read(&self, file: &str) -> String {
        fs::read_to_string(self.root().join(file)).unwrap_or_default()
    }
    pub fn policy(&self, image: &str, mode: &str) {
        let backend = object! {
            "image" => image, "workdir" => "/app", "env" => object! {"MODE" => mode},
            "keyMode" => "image-id"
        };
        let config = object! {"containers" => object! {"backend" => backend}};
        self.write("squeal.config.json", &to_string(&config));
    }
    pub fn allow(&self, enabled: bool) {
        let entry = object! {"enabled" => enabled, "targets" => "all"};
        let entries = object! {self.root().to_str().unwrap() => entry};
        self.write(
            "user/squeal/containers.json",
            &to_string(&object! {"allow" => entries}),
        );
    }
    pub fn runner(&self) -> ContainerRunner<'_> {
        self.runner_in(&self.env)
    }
    pub fn runner_in<'a>(&self, env: &'a WorktreeEnv) -> ContainerRunner<'a> {
        ContainerRunner::new(
            env,
            ContainerOptions {
                worktree_id: "work1234".into(),
                target: "backend".into(),
                runner: "process".into(),
                project: "unit".into(),
                common_dir: self.root().join("git"),
                git_dir: self.root().join("git/worktrees/here"),
                bundle: self.root().join("bundle"),
                cache: self.root().join("cache"),
                log_root: self.root().join("logs"),
            },
        )
    }
}
