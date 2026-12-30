//! 032-1152: a second daemon from an open session.
use super::*;

#[test]
fn shell_prevents_a_restart_before_rollback() {
    restart(&["--rollback", "--yes"]);
}

#[test]
fn shell_prevents_a_restart_before_upgrade() {
    restart(&[
        "--native",
        "--version",
        "0.2.0-beta.105",
        "--yes",
        "--claude",
    ]);
}

#[test]
fn shell_prevents_a_restart_before_uninstall() {
    restart(&["--uninstall", "--yes"]);
}

fn restart(args: &[&str]) {
    if !has_packer() {
        return;
    }
    let tmp = temp();
    let h = tmp.path();
    let repo = live::Repo::new(h, "repo");
    write(h, "bin/squeal", TS);
    pack(h, Path::new(BIN), env!("SQUEAL_VERSION"));
    ok(repo
        .cmd(BIN)
        .args(["update", "--yes"])
        .args(channel::opt_in()));
    fixture::release(h, "0.2.0-beta.105");
    ok(repo.cmd(h.join("bin/squeal")).arg("start"));
    let check = || ok(repo.cmd(BIN).args(["update", "--check"]));
    let report = check();
    let pid = report
        .split_once("native clone daemon PID ")
        .unwrap()
        .1
        .split_once(':')
        .unwrap()
        .0;
    // Launch from the old version exactly once, between its exit and the
    // installer's final census. The launch must return at once without a new PID.
    write(
        h,
        "restart.cjs",
        r#"
const cp = require('node:child_process'), fs = require('node:fs');
const {HOME,OLD_PID} = process.env;
const exec = cp.execFileSync;
cp.execFileSync = (cmd,args,...rest) => {
  if (cmd==='ps' && args.includes('pid=,args=') && !fs.existsSync(HOME+'/attempted')) {
    const stat='/proc/'+OLD_PID+'/stat';
    if (!fs.existsSync(stat) || /\) [ZXx] /.test(fs.readFileSync(stat,'utf8'))) {
      const opts={cwd:HOME+'/repo',timeout:20000,encoding:'utf8',env:{...process.env,NODE_OPTIONS:''}};
      const run=(...args)=>exec(HOME+'/bin/squeal',args,opts);
      const start=cp.spawnSync(HOME+'/bin/squeal',['start'],{...opts,timeout:2000});
      if (start.status!==3 || !start.stderr.includes('switching')) throw Error(JSON.stringify(start));
      const report=run('update','--check');
      if (report.includes('native clone daemon PID')) throw Error(report);
      fs.writeFileSync(HOME+'/attempted',report);
    }
  }
  return exec(cmd,args,...rest);
};
"#,
    );
    ok(cmd(h, true).args(args).env("OLD_PID", pid).env(
        "NODE_OPTIONS",
        format!("--require={}", h.join("restart.cjs").display()),
    ));
    assert!(h.join("attempted").exists());
    assert!(!check().contains("native clone daemon PID"));
    if args[0] == "--native" {
        assert_eq!(
            h.join("native/current").read_link().unwrap(),
            Path::new("versions/0.2.0-beta.105")
        );
    } else {
        assert!(!h.join("native/current").is_symlink());
    }
}
