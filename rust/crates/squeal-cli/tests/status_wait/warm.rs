//! 032-1128: the checkpoint owns fresh runs, not a stored result.
use super::*;

#[test]
fn warmup_reruns_current_tests_and_owns_only_this_checkpoints_reads() {
    let r = Repo::new();
    fs::write(
        r.root.join("squeal.config.json"),
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "observe":{"runtimeInputs":false},"slow":{"include":["x.test.mjs"]},
        "baseline":{"onStart":"lookup-only"}}"#,
    )
    .unwrap();
    fs::write(r.root.join(".gitignore"), "one.dat\ntwo.dat\n").unwrap();
    for path in ["one.dat", "two.dat"] {
        fs::write(r.root.join(path), path).unwrap();
    }
    fs::write(
        r.root.join("x.test.mjs"),
        r#"import test from 'node:test'; import fs from 'node:fs';
        test('fresh',()=>{let second=fs.existsSync('../flag');
            fs.appendFileSync('../runs','x');
            fs.readFileSync(second?'two.dat':'one.dat');
            if(second)throw Error('fresh failure')});"#,
    )
    .unwrap();
    let runs = || fs::read_to_string(r.home.join("runs")).unwrap();
    let first = r.run(&["warmup"], 0);
    assert_eq!(runs(), "x");
    fs::write(r.home.join("flag"), "").unwrap();
    let second = r.run(&["warmup"], 1);
    assert_eq!(runs(), "xx");
    assert!(
        first.contains("one.dat") && !first.contains("two.dat"),
        "{first}"
    );
    assert!(
        second.contains("two.dat")
            && !second.contains("one.dat")
            && second.contains("fresh failure"),
        "{second}"
    );
}

#[test]
fn warmup_caps_reads_and_leaves_out_a_declared_ignored_path() {
    let r = Repo::new();
    fs::write(
        r.root.join("squeal.config.json"),
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "slow":{"include":["x.test.mjs"]}, "inputs":["data/00"],
        "baseline":{"onStart":"lookup-only"}}"#,
    )
    .unwrap();
    fs::write(r.root.join(".gitignore"), "data/\n").unwrap();
    fs::create_dir(r.root.join("data")).unwrap();
    for i in 0..53 {
        fs::write(r.root.join(format!("data/{i:02}")), "").unwrap();
    }
    fs::write(r.root.join("x.test.mjs"),r#"import t from 'node:test';import fs from 'node:fs';
        t('reads',()=>{for(let i=52;i>=0;i--)fs.readFileSync(`data/${String(i).padStart(2,'0')}`)})"#).unwrap();
    let out = r.run(&["warmup"], 0);
    assert!(
        out.contains("52 gitignored paths") && out.contains("and 2 more"),
        "{out}"
    );
    assert!(out.contains("data/01") && out.contains("data/50"), "{out}");
    assert!(
        !out.contains("data/00") && !out.contains("data/51"),
        "{out}"
    );
}
