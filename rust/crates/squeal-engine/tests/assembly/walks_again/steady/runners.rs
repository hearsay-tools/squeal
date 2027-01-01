//! The same with the runners that list in a session of their own. A first part
//! names no test of pytest, so there an edit begins the whole listing at once.
use super::*;

fn vitest(t: &Scratch) {
    let own = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest");
    cancel::link(t, "vitest", own.into());
    t.write(
        "squeal.config.json",
        r#"{"coverage":{"enabled":false},"runner":{"tierSize":2}}"#,
    );
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:2}};",
    );
}

/// Eight tests load `t05`, and the last one only itself.
fn chain(
    name: &str,
    prepare: impl Fn(&Scratch),
    write: fn(&Scratch, usize, &str),
    file: fn(usize) -> String,
) {
    let t = Scratch::new(&format!("steady-{name}"));
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    prepare(&t);
    for n in 0..9 {
        write(&t, n, if n == 7 { "value!==2" } else { "true" });
    }
    let source = file(5).replace(".test", "");
    let export = |n: usize| match name {
        "jest" => format!("module.exports={n};"),
        _ => format!("export default {n};"),
    };
    t.write(&source, &export(1));
    let takes = |n| if n == 8 { 4_000 } else { 200 };
    let mut day = Day::of_engine(t, Seed::default(), takes, file);
    day.pace = 3;
    day.t.write(&source, &export(2));
    day.e.reconcile();
    let told = |day: &Day| day.told.iter().filter(|t| t.1 != file(8)).count();
    let mut edits = 0;
    while told(&day) < 8 {
        edits += 1;
        assert!(edits < 30, "{:?} {:?}", day.lists, day.told);
        day.edit(&file(8));
        day.until(day.now + 3_000);
    }
    for n in 0..8 {
        let of = day.of(n);
        assert_eq!(of.len(), 1, "{n}: {:?}", day.told);
        assert_eq!(of[0].1, n != 7, "{n}");
    }
    day.until_rest();
    day.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn every_importer_has_its_turn_in_vitest() {
    let write = |t: &Scratch, n, good: &str| {
        let text = held(n, good).replace(
            "import test from 'node:test'",
            "import {test} from 'vitest'",
        );
        let text = if n == 8 {
            text.replace("import value from './t05.mjs';", "const value=0;")
        } else {
            text
        };
        t.write(&test(n), &text);
    };
    chain("vitest", vitest, write, test);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn every_importer_has_its_turn_in_jest() {
    let (_home, kit) = jest_looks::kit();
    let prepare = |t: &Scratch| {
        cancel::link(t, "jest", kit.clone());
        t.write("package.json", r#"{"name":"kit","private":true}"#);
        t.write("squeal.config.json", r#"{"jest":[{"name":"kit","config":"jest.config.js"}],"coverage":{"enabled":false},"runner":{"tierSize":2}}"#);
        t.write(
            "jest.config.js",
            "module.exports={testEnvironment:'node',testMatch:['<rootDir>/t*.test.js']};",
        );
    };
    let write = |t: &Scratch, n, good: &str| {
        let text = held(n, good)
            .replace("import test from 'node:test';", "")
            .replace("import fs from 'node:fs'", "const fs=require('fs')")
            .replace(
                "import value from './t05.mjs'",
                if n == 8 {
                    "const value=0"
                } else {
                    "const value=require('./t05.js')"
                },
            );
        t.write(&format!("t{n:02}.test.js"), &text);
    };
    chain("jest", prepare, write, |n| format!("t{n:02}.test.js"));
}
