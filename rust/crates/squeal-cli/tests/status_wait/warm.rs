//! 032-1128: the checkpoint owns fresh runs, not a stored result.
use super::*;

#[test]
fn warmup_reruns_current_tests_and_owns_only_this_checkpoints_reads() {
    let r = Repo::new();
    fs::write(r.root.join("squeal.config.json"),r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"observe":{"runtimeInputs":false},"slow":{"include":["x.test.mjs"]},"baseline":{"onStart":"lookup-only"}}"#).unwrap();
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
