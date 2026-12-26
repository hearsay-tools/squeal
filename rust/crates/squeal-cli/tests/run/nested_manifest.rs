//! 032-880: a test loads a folder of a nested repository, and `package.json`
//! says which file that is. No runner names the manifest, but it counts.
use super::repo::Repo;
use std::{fs, os::unix::fs::symlink};

const LOADS: [(&str, &str); 6] = [
    ("direct.test.mjs", "x=createRequire(import.meta.url)('DIR')"),
    (
        "named.test.mjs",
        "load=createRequire(import.meta.url),x=load('DIR')",
    ),
    (
        "known.test.mjs",
        "require=createRequire(import.meta.url),x=require('DIR')",
    ),
    ("known.test.cjs", "x=require('DIR')"),
    ("computed.test.cjs", "dir=['DIR'].join(),x=require(dir)"),
    (
        "linked.test.mjs",
        "x=createRequire(import.meta.url)('./link')",
    ),
];

const NODE: &str = r#"{"nodeTest":[{"name":"app","include":["*.test.*js"]}]}"#;

fn counts(vitest: bool) {
    let r = Repo::new();
    if vitest {
        r.only_vitest("globals:false", "");
    } else {
        r.put("squeal.config.json", NODE);
    }
    fs::create_dir_all(r.root.join("sub/lib")).unwrap();
    let git = r.cmd("git").args(["init", "-q", "sub"]).status();
    assert!(git.unwrap().success());
    symlink("sub/lib", r.root.join("link")).unwrap();
    let export = |file: &str, x| r.put(&format!("sub/lib/{file}"), &format!("module.exports={x};"));
    export("one.js", 1);
    export("two.js", 2);
    export("index.js", 1);
    let main = |file| {
        r.put(
            "sub/lib/package.json",
            &format!(r#"{{"type":"commonjs","main":"{file}"}}"#),
        );
    };
    main("one.js");
    let mut tests = vec![];
    for (name, load) in LOADS {
        // Both runners name the manifest behind the link (032-909), where
        // nothing is followed: no saved result. Vitest has no test in CommonJS.
        if name.starts_with("linked") || vitest && name.ends_with(".cjs") {
            continue;
        }
        let import = match (vitest, name.ends_with(".cjs")) {
            (true, _) => "import {test} from 'vitest';import {createRequire} from 'node:module';",
            (_, true) => "const {test}=require('node:test');",
            _ => "import {test} from 'node:test';import {createRequire} from 'node:module';",
        };
        let load = load.replace("DIR", "./sub/lib");
        let body = "test('loads',()=>{if(x!==1)throw Error('ouch')});";
        r.put(name, &format!("{import}const {load};{body}"));
        tests.push(name);
    }
    let all = |step: &str, code| {
        println!("{step}");
        r.cli(&["run", "tests", "--wait", "30000"], code);
        for test in &tests {
            println!("{step}: {test}");
            r.cli(&["status", "--wait", "5000", test], code);
        }
    };
    all("first", 0);
    for stopped in [false, true] {
        let step = |step: &str, change: &dyn Fn(), code| {
            if stopped {
                r.stop();
            }
            change();
            all(step, code);
        };
        let remove = |file: &str| fs::remove_file(r.root.join("sub/lib").join(file)).unwrap();
        step("another main", &|| main("two.js"), 1);
        step("the first main", &|| main("one.js"), 0);
        step("a main that is not there", &|| main("new"), 0);
        step("and now it is", &|| export("new.js", 2), 1);
        step("and gone", &|| remove("new.js"), 0);
        // Then the root's manifest decides, and with Vitest that says ES modules.
        let code = i32::from(vitest);
        step("no manifest", &|| remove("package.json"), code);
        step("a new manifest", &|| main("two.js"), 1);
        step("the first again", &|| main("one.js"), 0);
    }
}

#[test]
fn the_manifest_of_a_nested_folder_counts() {
    counts(false);
}
#[test]
#[ignore = "requires pnpm install"]
fn vitest_the_manifest_of_a_nested_folder_counts() {
    counts(true);
}

/// The runner names the file by its real path, and nothing says it was a link.
fn follows(link: &str) {
    let r = Repo::new();
    r.put("squeal.config.json", NODE);
    // No name of a file can be made of these.
    let root = r#"{"main":"./","module":".","browser":".git/x"}"#;
    r.put("package.json", root);
    let git = r.cmd("git").args(["init", "-q", "sub"]).status();
    assert!(git.unwrap().success());
    for x in [1, 2] {
        fs::create_dir(r.root.join(format!("sub/v{x}"))).unwrap();
        r.put(
            &format!("sub/v{x}/index.js"),
            &format!("module.exports={x};"),
        );
    }
    let point = |to: &str| {
        let _ = fs::remove_file(r.root.join(link));
        symlink(r.root.join("sub").join(to), r.root.join(link)).unwrap();
    };
    let head = "import {test} from 'node:test';import {createRequire} from 'node:module';";
    let tests = [
        ("a.test.mjs", "import x from './LINK/index.js';"),
        (
            "b.test.mjs",
            "const x=createRequire(import.meta.url)('./LINK');",
        ),
    ];
    for (name, load) in tests {
        let body = "test('loads',()=>{if(x!==1)throw Error('ouch')});";
        r.put(name, &format!("{head}{}{body}", load.replace("LINK", link)));
    }
    point("v1");
    for stopped in [false, true] {
        for (to, code) in [("v1", 0), ("v2", 1), ("v1", 0)] {
            if stopped {
                r.stop();
            }
            point(to);
            r.cli(&["run", "tests", "--wait", "30000"], code);
            for (name, _) in tests {
                r.cli(&["status", "--wait", "5000", name], code);
            }
        }
    }
}

#[test]
fn a_link_that_leads_to_another_nested_folder_counts() {
    follows("link");
    follows("sub/link");
}
