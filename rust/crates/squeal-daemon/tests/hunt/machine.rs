//! `HUNT_MACHINE=1`: the tests run on "another machine", as in the load check
//! (bench/beta-check/load/project.py). It is an `ssh` that runs the command
//! here, in a home folder of its own. If the machine is gone no test runs, so
//! every answer of this arm came from there.
use crate::{hunt_engine::journal::Repo, journal::Journal};
use squeal_json::{array, object};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    sync::Arc,
};

pub fn asked() -> bool {
    std::env::var("HUNT_MACHINE").is_ok_and(|v| v == "1")
}

pub struct Machine {
    pub home: tempfile::TempDir,
}

impl Machine {
    pub fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        // Its trees are below the home, so all of them find Vitest here.
        let packages = home.path().join("node_modules");
        fs::create_dir(&packages).unwrap();
        symlink(super::world::vitest(), packages.join("vitest")).unwrap();
        Self { home }
    }

    pub fn start(&self, repo: &Repo, root: &Path, name: &str) -> Journal {
        let here = repo.root.parent().unwrap();
        self.reachable(repo, here);
        let reg = repo.registration_with(root, name, |vars| {
            let mut path = here.as_os_str().to_owned();
            path.push(":");
            path.push(&vars["PATH".as_ref() as &std::ffi::OsStr]);
            vars.insert("PATH".into(), path);
            vars.insert("XDG_RUNTIME_DIR".into(), here.into());
        });
        let mut j = Journal::start(&repo.scratch, &repo.writer, reg, 0, 100).unwrap();
        j.engine_mut()
            .configure_remote(|o| o.log = Arc::new(|line| eprintln!("machine: {line}")))
            .unwrap();
        assert!(j.engine().remote().is_some(), "HUNT no machine");
        j
    }

    /// The `ssh` and the pool, for all worktrees of `repo`.
    fn reachable(&self, repo: &Repo, here: &Path) {
        let ssh = here.join("ssh");
        if ssh.exists() {
            return;
        }
        let there = self.home.path().display();
        let text = format!(
            "#!/bin/sh\nset -eu\nHOME='{there}' PATH=\"$PATH:/usr/bin:/bin\"\nexport HOME PATH\ncd \"$HOME\"\nif test -f cut; then cat cut >> got; cat cut >&2; exit 255; fi\nfor cmd; do :; done\nexec sh -c \"$cmd\"\n"
        );
        fs::write(&ssh, text).unwrap();
        fs::set_permissions(&ssh, fs::Permissions::from_mode(0o755)).unwrap();
        let lane = object! {
            "target"=>"fake", "runners"=>array!["vitest"], "lanes"=>"all", "start"=>"eager",
            "planning"=>"remote", "environmentMode"=>"remote-key", "whenLost"=>"not-run",
            "diskCheck"=>object!{"enabled"=>false},
        };
        let pools = object! {"repositories"=>object!{repo.root.to_str().unwrap()=>lane}};
        fs::create_dir_all(here.join(".config/squeal")).unwrap();
        let text = squeal_json::to_string(&pools);
        fs::write(here.join(".config/squeal/pools.json"), text).unwrap();
    }
}
