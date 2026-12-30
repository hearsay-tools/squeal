use super::*;

// 032-1160: a reporter's child builds on the guest. The worker asks
// Vite for the entry by a computed name; the recorder sees no file read.
fn reporter(name: &str, extra: &str) -> Scratch {
    let t = Scratch::new(name);
    crate::scratch::project(&t, "output/\n", &[], &[], "");
    t.write("squeal.config.json",r#"{"inputs":["source.txt"],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write("source.txt", "ok");
    t.write(
        "vitest.config.mjs",
        r#"
import {execFileSync} from 'node:child_process';
export default {
  plugins:[{name:'prepare',configureVitest({vitest}) {
    vitest.config.reporters.push({onTestRunStart() {execFileSync(process.execPath,['build.cjs'])}});
  }}], test:{setupFiles:['./setup.mjs'],fileParallelism:false,maxWorkers:1}
};"#,
    );
    t.write(
        "setup.mjs",
        "import fs from 'node:fs';fs.mkdirSync('output/artifacts',{recursive:true})",
    );
    t.write("build.cjs",r#"
const fs=require('node:fs');
fs.mkdirSync('output/dist',{recursive:true});
const n=Number(fs.readFileSync('output/count',{flag:'a+'}).toString())+1;
fs.writeFileSync('output/count',String(n));
if(n<=2){
  fs.writeFileSync('output/dist/entry.js','export {value} from "./dep.js"');
  fs.writeFileSync('output/dist/dep.js','export const value='+JSON.stringify(fs.readFileSync('source.txt','utf8')));
}"#);
    t.write(
        "a.test.mjs",
        &format!(
            r#"
import {{it,expect}} from 'vitest';
import fs from 'node:fs';
it('loads',async()=>{{
  const path=['.','output','dist','entry.js'].join('/');
  {extra}
  expect((await import(/* @vite-ignore */ path)).value).toBe('ok');
}});"#
        ),
    );
    t
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn computed_guest_output_is_saved_on_build_rewrite_and_reuse() {
    let t = reporter("computed", "");
    let mut e = loopback(&t, "vitest", "remote");
    for round in ["build", "rewrite", "reuse"] {
        if round != "build" {
            let file = e.status().files[0].file.clone();
            e.request_again(&[file], true).unwrap();
        }
        let b = result(&mut e, 0);
        assert_eq!(b.files[0].decision, Decision::Accepted, "{round}: {b:?}");
        assert_eq!(b.files[0].remote.as_deref(), Some("fake"));
        assert!(b.files[0].ignored_computed);
        assert_eq!(
            b.files[0].states[0].outcome,
            Outcome::Pass,
            "{round}: {b:?}"
        );
        assert!(e.status().files[0].current);
    }
    let key = e.status().files[0].key.clone();
    t.write("source.txt", "new");
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        e.status().files[0].key != key
    });
    assert!(!e.status().files[0].current);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ordinary_read_of_the_same_computed_guest_output_still_refuses() {
    let t = reporter("both", "fs.readFileSync(path);");
    let mut e = loopback(&t, "vitest", "remote");
    let b = result(&mut e, 0);
    assert_eq!(b.files[0].decision, Decision::Unknown, "{b:?}");
    assert!(
        b.failure
            .unwrap()
            .to_string()
            .contains("output/dist/entry.js exists only")
    );
    assert_eq!(e.status().files[0].phase, Some(Phase::Unknown));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn guest_only_exception_needs_all_the_evidence() {
    for (case, path) in [
        ("older", "output/file.js"),
        ("static", "output/file.js"),
        ("ordinary", "output/file.js"),
        ("visible", "file.js"),
        ("different", "output/file.js"),
        ("dependency", "output/node_modules/pkg/file.js"),
    ] {
        let t = Scratch::new(case);
        t.write(".gitignore", "output/\n");
        t.write("squeal.config.json",r#"{"remote":{"ignoredInputs":"refuse"},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
        if case == "different" {
            fs::create_dir_all(t.0.join("repo/output")).unwrap();
            t.write(path, "local");
        }
        let observation = match case {
            "older" => object! {"modules"=>array![path]},
            "ordinary" => {
                object! {"modules"=>array![path],"computedOnly"=>array![path],"direct"=>array![path]}
            }
            _ => object! {"modules"=>array![path],"computedOnly"=>array![path]},
        };
        let closure = if case == "static" {
            array![path]
        } else {
            array![]
        };
        let mut e = setup(
            &t,
            lane("box", "not-run"),
            object! {"files"=>array!["a.test.mjs"],"read"=>path,"observation"=>observation,"closure"=>closure},
        );
        let b = result(&mut e, 0);
        assert_eq!(b.files[0].decision, Decision::Unknown, "{case}: {b:?}");
        assert_eq!(b.end, End::Completed, "{case}: {b:?}");
        assert!(
            b.files[0].states[0]
                .summary
                .as_ref()
                .unwrap()
                .to_string()
                .contains(path),
            "{case}: {b:?}"
        );
        assert!(!b.files[0].ignored_computed);
        for now in [1, 1000, 60_000, 180_000] {
            assert!(pump(&mut e, now).is_none());
            assert_eq!(e.status().files[0].phase, Some(Phase::Unknown), "{case}");
        }
        e.shutdown().unwrap();
        let calls = fs::read_to_string(t.0.join("calls")).unwrap();
        assert_eq!(calls.matches(" run ").count(), 1, "{case}: {calls}");
    }
}
