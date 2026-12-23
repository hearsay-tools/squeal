use super::*;

fn wide(all: bool) {
    let tmp = repo();
    let path = tmp.path().join("repo").canonicalize().unwrap();
    let root = path.to_str().unwrap();
    fs::create_dir(path.join("node_modules")).unwrap();
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
    std::os::unix::fs::symlink(
        package.canonicalize().unwrap(),
        path.join("node_modules/vitest"),
    )
    .unwrap();
    fs::write(path.join(".gitignore"), "node_modules/\n").unwrap();
    fs::write(path.join("package.json"), "{}").unwrap();
    fs::write(
        path.join("squeal.config.json"),
        r#"{"coverage":{"enabled":false},"lint":{"enabled":false}}"#,
    )
    .unwrap();
    fs::write(
        path.join("vitest.config.mjs"),
        r#"
import {appendFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
createInterface({input:process.stdin}).on('line', line => {
  const {m,a} = JSON.parse(line.slice(20));
  if (m === 'run') appendFileSync('../tiers', a[0].length+':'+a[1].workers+'\n');
});
export default {test:{cache:false,isolate:false,include:['*.test.mjs']}};
"#,
    )
    .unwrap();
    fs::write(path.join("common.mjs"), "export const x = 1;").unwrap();
    fs::write(path.join("mid.mjs"), "export {x} from './common.mjs';").unwrap();
    for i in 0..51 {
        fs::write(path.join(format!("{i}.test.mjs")),"import {it} from 'vitest'; import {x} from './mid.mjs'; it('x',()=>{if(!x)throw Error()});").unwrap();
    }
    let d = Daemon::init(&path);
    let reg = d.register(root, None, false);
    let id = reg["registration"].as_str().unwrap();
    // `hostSlots` by default: all CPUs but one.
    let cpus = d.call("stats", &[])["capacity"]["limit"].as_i64().unwrap();
    let limit = (cpus - 1).max(1);
    // A one-slot host must complete 51 serial Vitest runs, not one wide run.
    let wait = if limit == 1 { "60000" } else { "20000" };
    if all {
        let args = ["--all", "--wait", "--timeout-ms", wait];
        assert_eq!(json(&d, "bench-run", root, id, &args, 0)["passed"], 51);
    } else {
        let args = ["--wait", wait, "common.mjs", "--json"];
        let s = json(&d, "bench-status", root, id, &args, 0);
        assert_eq!(s["selection"]["tests"].as_array().unwrap().len(), 51);
    }
    let tiers = fs::read_to_string(tmp.path().join("tiers")).unwrap();
    if limit == 1 {
        assert_eq!(tiers, "1:1\n".repeat(51));
    } else {
        let (files, workers) = tiers.lines().next().unwrap().split_once(':').unwrap();
        assert!(files.parse::<usize>().unwrap() > 4, "{tiers}");
        if limit == 3 {
            assert_eq!(workers, "3");
        }
    }
    // A broad edit keeps a short first tier. Both broad wait forms must
    // wake the delayed remainder and drain it as backlog, not edit tiers.
    if limit > 1 {
        fs::write(path.join("common.mjs"), "export const x = 2;").unwrap();
        if all {
            assert_eq!(json(&d, "bench-run", root, id, ALL, 0)["passed"], 51);
        } else {
            let args = ["--wait", wait, "common.mjs", "--json"];
            assert_eq!(
                json(&d, "bench-status", root, id, &args, 0)["wait"]["result"],
                "pass"
            );
        }
        let log = fs::read_to_string(tmp.path().join("tiers")).unwrap();
        let sizes: Vec<usize> = log[tiers.len()..]
            .lines()
            .map(|l| l.split_once(':').unwrap().0.parse().unwrap())
            .collect();
        assert_eq!(sizes.iter().sum::<usize>(), 51, "{sizes:?}");
        assert!(sizes[0] <= 4 && sizes.iter().any(|&s| s > 4), "{sizes:?}");
    }
    d.shutdown();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn wide_all() {
    wide(true)
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn wide_named() {
    wide(false)
}
