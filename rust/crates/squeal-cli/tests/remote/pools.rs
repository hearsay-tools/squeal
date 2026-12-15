use squeal_json::{Value, object, parse, to_string};
use std::{fs, path::PathBuf, process::Command};

struct User {
    _dir: tempfile::TempDir,
    home: PathBuf,
    root: String,
}
impl User {
    fn new() -> Self {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let home = dir.path().canonicalize().unwrap();
        let root = home.join("work").display().to_string();
        fs::create_dir_all(home.join("work/src")).unwrap();
        fs::create_dir(home.join("squeal")).unwrap();
        fs::write(home.join("squeal/pools.json"),r#"{
            "pools":{"local":{"provider":"local","maxLeases":2},
            "cloud":{"provider":"command","keep":1,"keepHours":2,"providerConfig":{
              "acquire":["unused"],"sleep":["/bin/sh","-c","echo sleep:$SQUEAL_MACHINE_ID >> $HOME/log"],
              "release":["/bin/sh","-c","echo release:$SQUEAL_RELEASE_REASON >> $HOME/log"]}}},
            "repositories":{"/repo":{"stack":["local","cloud"]}}}"#).unwrap();
        Self {
            _dir: dir,
            home,
            root,
        }
    }
    fn registry(&self) -> PathBuf {
        self.home.join("squeal/remote-machines.json")
    }
    fn write(&self, rows: Vec<Value>) {
        fs::write(
            self.registry(),
            to_string(&object!("v"=>1, "machines"=>rows)),
        )
        .unwrap();
    }
    fn run(&self, args: &[&str], code: i32) -> (String, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
            .env_clear()
            .current_dir(self.home.join("work/src"))
            .env("PATH", "/bin:/usr/bin")
            .env("SQUEAL_TEST_NOW_MS", "7200000")
            .envs(
                [
                    "HOME",
                    "XDG_CONFIG_HOME",
                    "XDG_STATE_HOME",
                    "XDG_RUNTIME_DIR",
                    "TMPDIR",
                ]
                .map(|key| (key, &self.home)),
            )
            .args(args)
            .output()
            .unwrap();
        let err = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(code), "{err}");
        (String::from_utf8(output.stdout).unwrap(), err)
    }
}
fn row(root: &str, provider: &str, id: &str, pool: &str, held: bool) -> Value {
    let lease = held.then(
        || object!("worktreeId"=>id,"worktreeRoot"=>root,"scope"=>"other","leaseSeenAt"=>7188000),
    );
    object!("provider"=>provider,"id"=>id,"worktreeId"=>id,"worktreeRoot"=>root,"repositoryKey"=>"/repo",
    "pool"=>pool,"slotIndex"=>0,"template"=>"vm","destination"=>"host","sshArgs"=>Vec::<Value>::new(),"places"=>object!(),
    "capabilities"=>object!("sleepOnIdle"=>provider=="command"),"status"=>if held {"awake"}else{"detached"},
    "createdAt"=>0,"lastUsedAt"=>3600000,"lease"=>lease)
}

#[test]
fn pools_split_slots_machines_and_orphans_and_count_only_private_removals() {
    let user = User::new();
    let gone = format!("{}/gone", user.home.display());
    user.write(vec![
        row(&user.root, "slot", "slot:local:0", "local", true),
        row(&user.root, "command", "cmd:up", "cloud", true),
        row(&gone, "command", "cmd:idle", "cloud", false),
        row(&gone, "ssh", "old", "gone", false),
    ]);
    let (out, err) = user.run(&["remote", "list"], 0);
    assert_eq!(
        err,
        "squeal remote is deprecated: use squeal pools, which gives the same answer.\n"
    );
    for needle in [
        "pool local (local): leased 1 / 2",
        "  slot 0 ",
        "(other), heartbeat 12 s ago",
        "pool cloud (command): leased 1 / no maxLeases",
        "template vm  leased by",
        "no daemon for 1 h 0 min  template vm  unleased, kept 1 of keep 1, 1 h 0 min left of keepHours 2",
        "pool gone: orphaned",
        "1 machine of removed worktrees; `squeal pools prune` releases it.",
    ] {
        assert!(out.contains(needle), "{needle}: {out}");
    }
    let (json, err) = user.run(&["remote", "list", "--json"], 0);
    assert!(err.is_empty());
    let v = parse(&json).unwrap();
    assert_eq!(v["machines"].as_array().unwrap().len(), 3);
    assert_eq!(v["machines"][1]["keepHoursLeftMs"], Value::Int(3600000));
    assert_eq!(v["machines"][2]["orphaned"], Value::Bool(true));
    assert_eq!(v["slots"][0]["heartbeatAgeMs"], Value::Int(12000));
    assert_eq!(
        v["pools"]["cloud"],
        object!("provider"=>"command","maxLeases"=>Value::Null,"leased"=>1,"keep"=>1,"kept"=>1,"orphaned"=>false)
    );
    assert_eq!(json, user.run(&["pools", "list", "--json"], 0).0);
}
