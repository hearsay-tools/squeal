//! 032-613: a branch without a link, or with a folder in its place, and back.
//! What the runs there left must not answer once the link is back.
use super::repo::Repo;
use std::{fs, os::unix::fs::symlink, path::Path};

const LOADS: [(&str, &str); 3] = [
    ("static", "import x from './link/index.js';"),
    ("through", "import x from './helper.mjs';"),
    (
        "computed",
        "const x=(await import(['./link/index.js'].join())).default;",
    ),
];
const EXPORT: &str = "export default 1;";

fn repo(vitest: bool) -> Repo {
    let r = Repo::new();
    if vitest {
        r.only_vitest("globals:false", "");
    } else {
        let config = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}]}"#;
        r.put("squeal.config.json", config);
        r.put("package.json", r#"{"type":"module"}"#);
    }
    let from = if vitest { "vitest" } else { "node:test" };
    r.put(
        "helper.mjs",
        "import x from './link/index.js';export default x;",
    );
    for (name, load) in LOADS {
        let body = "test('loads',()=>{if(x!==1)throw Error('ouch')});";
        let text = format!("import {{test}} from '{from}';{load}{body}");
        r.put(&format!("{name}.test.mjs"), &text);
    }
    r
}

/// Every wait ends with the outcome that the files have by then.
fn follows(r: &Repo, code: i32) {
    r.cli(&["run", "tests", "--wait", "30000"], code);
    for (name, _) in LOADS {
        println!("{name}");
        let file = format!("{name}.test.mjs");
        r.cli(&["status", "--wait", "5000", &file], code);
    }
}

fn take(r: &Repo) {
    let link = r.root.join("link");
    if link.is_symlink() {
        fs::remove_file(link).unwrap();
    } else {
        fs::remove_dir_all(link).unwrap();
    }
}

fn folder(at: &Path, text: &str) {
    fs::create_dir_all(at).unwrap();
    fs::write(at.join("index.js"), text).unwrap();
}

/// `code` is the outcome with the link there.
fn goes_and_comes_back(vitest: bool, to: &str, code: i32) {
    let r = repo(vitest);
    folder(&r.root.join(to), EXPORT);
    let linked = |step| {
        println!("the link, {step}");
        symlink(to, r.root.join("link")).unwrap();
        follows(&r, code);
        r.stop();
        println!("by a new daemon");
        follows(&r, code);
        take(&r);
    };
    // Only a link that stays in the project leaves a pass behind (032-1005).
    if code == 3 {
        symlink(to, r.root.join("link")).unwrap();
        follows(&r, code);
        take(&r);
        println!("nothing");
        follows(&r, 1);
        linked("after nothing");
    }
    for (text, there) in [(EXPORT, 0), ("export default 2;", 1)] {
        println!("a folder with {text}");
        folder(&r.root.join("link"), text);
        follows(&r, there);
        take(&r);
        linked("after a folder");
    }
}

#[test]
fn a_link_that_leads_outside_goes_and_comes_back() {
    goes_and_comes_back(false, "../out", 3);
}
#[test]
#[ignore = "requires pnpm install"]
fn vitest_a_link_that_leads_outside_goes_and_comes_back() {
    goes_and_comes_back(true, "../out", 3);
}
#[test]
fn a_link_in_the_project_goes_and_comes_back() {
    goes_and_comes_back(false, "pkg", 0);
}
#[test]
#[ignore = "requires pnpm install"]
fn vitest_a_link_in_the_project_goes_and_comes_back() {
    goes_and_comes_back(true, "pkg", 0);
}

/// Vite then names a module by the link, and git tells of an edit by the file.
#[test]
#[ignore = "requires pnpm install"]
fn vitest_with_links_kept_as_they_are_sees_an_edit_behind_one() {
    let r = repo(true);
    let config = "export default {resolve:{preserveSymlinks:true},\
        test:{globals:false,include:['*.test.mjs']}};";
    r.put("vitest.config.mjs", config);
    folder(&r.root.join("link"), EXPORT);
    follows(&r, 0);
    take(&r);
    folder(&r.root.join("pkg"), EXPORT);
    symlink("pkg", r.root.join("link")).unwrap();
    let mut wrong = vec![];
    for x in [1, 2, 1, 2] {
        folder(&r.root.join("pkg"), &format!("export default {x};"));
        let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
        cmd.args(["run", "tests", "--wait", "30000"]);
        let out = cmd.output().unwrap();
        println!("{x}: {}", String::from_utf8_lossy(&out.stdout));
        // Some keep no result.
        if ![Some(x - 1), Some(3)].contains(&out.status.code()) {
            wrong.push((x, out.status.code()));
        }
    }
    assert_eq!(wrong, []);
}
