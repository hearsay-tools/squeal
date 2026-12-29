//! 032-1152: a second daemon from an open session.
use super::*;

#[test]
fn shell_rechecks_a_restarted_daemon_before_rollback() {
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
    // installer's final census. The real endpoint has to drain both times.
    write(
        h,
        "restart.cjs",
        r#"
const cp = require('node:child_process'), fs = require('node:fs');
const {HOME,OLD_PID} = process.env;
const exec = cp.execFileSync;
cp.execFileSync = (cmd,args,...rest) => {
  if (cmd==='ps' && args.includes('pid=,args=') && !fs.existsSync(HOME+'/restarted')) {
    const stat='/proc/'+OLD_PID+'/stat';
    if (!fs.existsSync(stat) || /\) [ZXx] /.test(fs.readFileSync(stat,'utf8'))) {
      const opts={cwd:HOME+'/repo',timeout:20000,encoding:'utf8',env:{...process.env,NODE_OPTIONS:''}};
      const run=(...args)=>exec(HOME+'/bin/squeal',args,opts);
      const start=run('start');
      const status=run('status','--wait','15000','a.test.mjs');
      const report=run('update','--check');
      if (!report.includes('native clone daemon PID') || report.includes('PID '+OLD_PID+':')) throw Error(start+status+report);
      fs.writeFileSync(HOME+'/restarted',report);
    }
  }
  return exec(cmd,args,...rest);
};
"#,
    );
    ok(cmd(h, true)
        .args(["--rollback", "--yes"])
        .env("OLD_PID", pid)
        .env(
            "NODE_OPTIONS",
            format!("--require={}", h.join("restart.cjs").display()),
        ));
    assert!(h.join("restarted").exists());
    assert!(!check().contains("native clone daemon PID"));
    assert_eq!(fs::read_to_string(h.join("bin/squeal")).unwrap(), TS);
}
