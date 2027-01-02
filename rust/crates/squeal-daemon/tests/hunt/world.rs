//! The project of the hunt, and what each of its tests does with the files that
//! are on the disk now. That is worked out here, without Squeal.
use super::{beside, disturb, first, groups, lists, machine};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};

/// Files that import one module of their own. With the rest over 20, so that a
/// change of one input can still take the narrow way (a quarter of all files).
pub const MODULES: usize = 20;
pub const LISTED: &str = ".build/listed";

pub fn put(root: &Path, path: &str, text: &str) {
    let to = root.join(path);
    fs::create_dir_all(to.parent().unwrap()).unwrap();
    fs::write(to, text).unwrap();
}

pub fn test(body: &str) -> String {
    format!(
        "import {{test}} from 'vitest';import fs from 'node:fs';
const even=v=>{{const s=String(v).trim();if(s===''||Number(s)%2!==0)throw Error('odd '+s)}};
{body}"
    )
}

pub fn imports(module: usize) -> String {
    test(&format!(
        "import v from './src/m{module}.mjs';\ntest('t',()=>even(v));\n"
    ))
}

pub fn config(value: usize) -> String {
    format!(
        "export default {{define:{{__CONF__:'{value}'}},test:{{cache:false,include:['*.test.mjs']}}}};\n"
    )
}

pub fn create(root: &Path) {
    let read = |path: &str| format!("fs.readFileSync('{path}','utf8')");
    put(root, "package.json", r#"{"type":"module","private":true}"#);
    put(root, "package-lock.json", r#"{"lockfileVersion":3}"#);
    // Git's list is what another machine gets.
    let built = if machine::asked() {
        ""
    } else {
        ".build/\nwalk/cache/\n"
    };
    put(root, "walk/a/file", "x");
    let busy = if disturb::asked() {
        "/.hunt-busy\n"
    } else {
        ""
    };
    put(root, ".gitignore", &format!("node_modules\n{busy}{built}"));
    put(
        root,
        "squeal.config.json",
        &format!(
            r#"{{{}"baseline":{{"onStart":"lookup-then-run-missing"}},"lint":{{"enabled":false}},"coverage":{{"enabled":false}}}}"#,
            groups::checks()
        ),
    );
    put(root, "vitest.config.mjs", &config(2));
    put(root, "src/pick.txt", "0");
    for i in 0..MODULES {
        put(root, &format!("src/m{i}.mjs"), "export default 2;\n");
        let text = imports(i) + &groups::more(i);
        put(root, &format!("p{i}.test.mjs"), &text);
    }
    let say = |body: String| test(&format!("test('t',()=>{{{body}}});\n"));
    put(
        root,
        "list.test.mjs",
        &say(format!("even(fs.readdirSync('{LISTED}').length)")),
    );
    // Vite takes `vx.mjs` before `vx.js`.
    // With lists each edit has a runner asked for this list again: one that may
    // not have heard of `vx.mjs`.
    let note: String = (0..if lists::asked() { MODULES } else { 0 })
        .map(|i| format!("import './src/m{i}.mjs';"))
        .collect();
    let import = format!("{note}import v from './{LISTED}/vx';\ntest('t',()=>even(v));\n");
    put(root, "name.test.mjs", &test(&import));
    put(
        root,
        "out.test.mjs",
        &say(format!("even({})", read(".build/out.txt"))),
    );
    let pick = format!(
        "const n={}.trim();even(fs.readFileSync('.build/d'+n+'.txt','utf8'))",
        read("src/pick.txt")
    );
    put(root, "pick.test.mjs", &say(pick));
    put(root, "conf.test.mjs", &say("even(__CONF__)".into()));
    // As `vx`, but git and the listing see a new name here.
    put(root, "src/near.js", "export default 2;\n");
    let import = "import v from './src/near';\ntest('t',()=>even(v));\n";
    put(root, "near.test.mjs", &test(import));
    // A folder whose manifest leads out of it, until `far.mjs` comes (032-1413).
    put(root, "src/far/package.json", r#"{"main":"../led/far.mjs"}"#);
    put(root, "src/led/far.mjs", "export default 2;\n");
    let import = "import v from './src/far';\ntest('t',()=>even(v));\n";
    put(root, "far.test.mjs", &test(import));
    if beside::asked() {
        beside::create(root);
    }
    if first::asked() {
        first::create(root);
    }
    ignored(root);
}

/// What git does not carry to another worktree.
pub fn ignored(root: &Path) {
    put(root, &format!("{LISTED}/vx.js"), "export default 2;\n");
    put(root, &format!("{LISTED}/e0"), "2");
    if beside::asked() {
        beside::ignored(root);
    }
    if disturb::asked() {
        disturb::files(root);
    }
    put(root, ".build/out.txt", "2");
    put(root, ".build/d0.txt", "2");
    fs::create_dir_all(root.join("node_modules")).unwrap();
    if lists::asked() {
        lists::install(root);
    } else {
        symlink(vitest(), root.join("node_modules/vitest")).unwrap();
    }
}

pub fn vitest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../node_modules/vitest")
        .canonicalize()
        .expect("pnpm install comes first")
}

fn even(text: Option<String>) -> bool {
    let digits = |t: String| {
        let code = t.split("//").next().unwrap();
        code.replace(|c: char| !c.is_ascii_digit(), "")
    };
    text.map(digits)
        .and_then(|d| d.parse::<u64>().ok())
        .is_some_and(|n| n % 2 == 0)
}

/// As Node counts them: a link to a folder is one too.
fn entries(dir: &Path) -> Option<usize> {
    let mut count = 0;
    for entry in fs::read_dir(dir).ok()? {
        let path = entry.ok()?.path();
        count += 1;
        if path.is_dir() {
            count += entries(&path)?;
        }
    }
    Some(count)
}

/// Whether each test passes with the files that are there now.
pub fn truth(root: &Path) -> BTreeMap<String, bool> {
    let text = |path: &str| fs::read_to_string(root.join(path)).ok();
    let conf = || {
        let config = text("vitest.config.mjs").unwrap();
        even(Some(config.split('\'').nth(1).unwrap().into()))
    };
    let mut all = BTreeMap::new();
    for entry in fs::read_dir(root).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let Some(test) = name.strip_suffix(".test.mjs") else {
            continue;
        };
        let pass = match test {
            walk if walk.starts_with("walk") => {
                !text(&name).unwrap().contains("recursive") || {
                    let count = entries(&root.join("walk"));
                    count.is_some_and(|n| n.is_multiple_of(2))
                }
            }
            "list" => fs::read_dir(root.join(LISTED))
                .unwrap()
                .count()
                .is_multiple_of(2),
            "name" => {
                let first = text(&format!("{LISTED}/vx.mjs"));
                even(first.or_else(|| text(&format!("{LISTED}/vx.js"))))
            }
            "near" => even(text("src/near.mjs").or_else(|| text("src/near.js"))),
            "far" => even(text("src/far.mjs").or_else(|| text("src/led/far.mjs"))),
            "out" => even(text(".build/out.txt")),
            "pick" => {
                let n = text("src/pick.txt").unwrap();
                even(text(&format!(".build/d{}.txt", n.trim())))
            }
            "beside" => even(text(beside::READ)),
            "conf" => conf(),
            _ => {
                let own = text(&name).unwrap();
                let module = own.split("./src/").nth(1).unwrap();
                let module = module.split('\'').next().unwrap();
                even(text(&format!("src/{module}"))) && (!own.contains("__CONF__") || conf())
            }
        };
        all.insert(name, pass);
    }
    all
}

/// The same from Vitest itself, or the hunt compares with a wrong idea.
pub fn plain(root: &Path) -> BTreeMap<String, bool> {
    let tmp = tempfile::tempdir().unwrap();
    let to = tmp.path().join("out.json");
    let run = Command::new(std::env::var_os("SQUEAL_NODE").unwrap())
        .current_dir(root)
        .env("HUNT_PLAIN", "1")
        .args(["node_modules/vitest/vitest.mjs", "run", "--reporter=json"])
        .arg(format!("--outputFile={}", to.display()))
        .output()
        .unwrap();
    let text = fs::read_to_string(&to)
        .unwrap_or_else(|e| panic!("{e} {}", String::from_utf8_lossy(&run.stderr)));
    let json = squeal_json::parse(&text).unwrap();
    let files = json["testResults"].as_array().unwrap().iter();
    files
        .map(|file| {
            let name = Path::new(file["name"].as_str().unwrap()).file_name();
            let name = name.unwrap().to_str().unwrap().to_owned();
            (name, file["status"].as_str() == Some("passed"))
        })
        .collect()
}
