//! 032-717: `inputs` name a folder that git ignores. A test that reads it by a
//! program that is no Node tells us nothing of it, so the glob is all we have.
use super::repo::Repo;
use std::{fs, os::unix::fs::symlink, time::Duration};

const CAT: &str = "const t=execFileSync('sh',['-c','cat local/*.txt local/*/*.txt 2>/dev/null;true']).toString();appendFileSync(new URL('../count',import.meta.url),'x');if(t.includes('bad'))throw Error('ouch')";

/// `a` reads the folder, and `b` does not.
fn repo(vitest: bool, inputs: &str) -> Repo {
    let r = Repo::new();
    let mut config = format!(r#""inputs":{inputs}"#);
    if vitest {
        r.only_vitest("globals:false", "");
    } else {
        config.push_str(r#","nodeTest":[{"name":"app","include":["*.test.mjs"]}]"#);
    }
    r.put("squeal.config.json", &format!("{{{config}}}"));
    r.put(".gitignore", "node_modules\nlocal/\n");
    let from = if vitest { "vitest" } else { "node:test" };
    let test = |body| format!("import {{test}} from '{from}';test('t',()=>{{{body}}});");
    let read =
        "import {execFileSync} from 'node:child_process';import {appendFileSync} from 'node:fs';";
    r.put("a.test.mjs", &format!("{read}{}", test(CAT)));
    r.put("b.test.mjs", &test(""));
    fs::create_dir(r.root.join("local")).unwrap();
    r.put("local/a.txt", "good");
    r
}
#[track_caller]
fn all(r: &Repo, code: i32) -> String {
    r.cli(&["run", "--all", "--wait", "30000"], code)
}
fn hook(r: &Repo, name: &str, event: &str) -> String {
    use std::{io::Write, process::Stdio};
    let mut hook = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    hook.args(["hook", "claude-code", name])
        .stdin(Stdio::piped());
    let mut hook = hook.stdout(Stdio::piped()).spawn().unwrap();
    let payload = squeal_json::object! {
        "cwd"=>".",
        "session_id"=>"s",
        "hook_event_name"=>event,
        "source"=>"startup"
    };
    let mut stdin = hook.stdin.take().unwrap();
    stdin
        .write_all(squeal_json::to_string(&payload).as_bytes())
        .unwrap();
    drop(stdin);
    String::from_utf8(hook.wait_with_output().unwrap().stdout).unwrap()
}
fn runs(r: &Repo) -> usize {
    let count = r.root.with_file_name("count");
    fs::read(count).map_or(0, |x| x.len())
}

fn follows(vitest: bool, inputs: &str) {
    let r = repo(vitest, inputs);
    all(&r, 0);
    let nested = |text: &str| {
        fs::create_dir_all(r.root.join("local/in")).unwrap();
        r.put("local/in/c.txt", text);
    };
    for stopped in [false, true] {
        let step = |change: &dyn Fn(), code| {
            if stopped {
                r.stop();
            }
            change();
            all(&r, code);
            r.cli(&["status", "--wait", "5000", "a.test.mjs"], code);
            r.cli(&["status", "--wait", "5000", "b.test.mjs"], 0);
        };
        step(&|| r.put("local/a.txt", "bad"), 1);
        step(&|| r.put("local/a.txt", "good"), 0);
        step(&|| r.put("local/b.txt", "bad"), 1);
        step(&|| fs::remove_file(r.root.join("local/b.txt")).unwrap(), 0);
        step(&|| nested("bad"), 1);
        step(&|| nested("good"), 0);
        step(&|| fs::remove_dir_all(r.root.join("local/in")).unwrap(), 0);
        step(&|| fs::remove_dir_all(r.root.join("local")).unwrap(), 0);
        step(&|| nested("bad"), 1);
        let back = || {
            fs::remove_dir_all(r.root.join("local")).unwrap();
            fs::create_dir(r.root.join("local")).unwrap();
            r.put("local/a.txt", "good");
        };
        step(&back, 0);
        // A build that writes the same again.
        let before = runs(&r);
        step(&back, 0);
        assert_eq!(runs(&r), before);
    }
}

#[test]
fn an_ignored_file_that_inputs_name_counts() {
    follows(false, r#"["local/**"]"#);
    follows(false, r#"{"a.test.mjs":["loc*/**"]}"#);
}
#[test]
#[ignore = "requires pnpm install"]
fn vitest_an_ignored_file_that_inputs_name_counts() {
    follows(true, r#"["local/**"]"#);
}

#[test]
fn the_last_glob_that_matches_decides_for_an_ignored_file_too() {
    let r = repo(
        false,
        r#"["local/**","!local/log/**","!**/*.log","local/keep.log"]"#,
    );
    fs::create_dir(r.root.join("local/log")).unwrap();
    all(&r, 0);
    let ran = runs(&r);
    for path in ["local/log/x.txt", "local/y.log"] {
        r.put(path, "one");
        std::thread::sleep(Duration::from_millis(700));
        all(&r, 0);
        assert_eq!(runs(&r), ran, "{path}");
    }
    r.put("local/keep.log", "one");
    all(&r, 0);
    assert_eq!(runs(&r), ran + 1);
}

/// `**` before the folder does not name it, so nobody's `**/*.txt` goes there.
#[test]
fn a_glob_that_does_not_name_the_folder_does_not_look_into_it() {
    let r = repo(false, r#"["**/*.txt"]"#);
    all(&r, 0);
    let ran = runs(&r);
    r.put("local/new.txt", "one");
    std::thread::sleep(Duration::from_millis(700));
    all(&r, 0);
    assert_eq!(runs(&r), ran);
}

#[test]
fn too_many_files_leave_no_result_and_say_why() {
    let r = repo(false, r#"{"a.test.mjs":["local/**"]}"#);
    let many = r.root.join("local/many");
    fs::create_dir(&many).unwrap();
    for i in 0..10_001 {
        fs::File::create(many.join(i.to_string())).unwrap();
    }
    all(&r, 3);
    hook(&r, "session-start", "SessionStart");
    let why = "`inputs` name more than 10,000 files that git ignores";
    let status = r.cli(&["status", "--wait", "5000", "a.test.mjs"], 3);
    assert!(status.contains(why), "{status}");
    r.cli(&["status", "--wait", "5000", "b.test.mjs"], 0);
    r.put("local/a.txt", "bad");
    assert!(all(&r, 1).contains("ouch"));
    let told = hook(&r, "post-tool-use", "PostToolUse");
    assert!(
        told.contains(&format!("not a saved result: {why}")),
        "{told}"
    );
    fs::remove_dir_all(&many).unwrap();
    all(&r, 1);
    r.put("local/a.txt", "good");
    all(&r, 0);
}

#[test]
fn a_named_folder_that_is_a_link_leaves_no_result() {
    let r = repo(false, r#"{"a.test.mjs":["local/**"]}"#);
    let out = r.root.with_file_name("out");
    fs::rename(r.root.join("local"), &out).unwrap();
    symlink("../out", r.root.join("local")).unwrap();
    r.put(".gitignore", "node_modules\nlocal\n");
    all(&r, 3);
    let status = r.cli(&["status", "--wait", "5000", "a.test.mjs"], 3);
    assert!(status.contains("cannot be listed"), "{status}");
    r.cli(&["status", "--wait", "5000", "b.test.mjs"], 0);
}

/// Nothing tells of an edit there, so the test keeps no result. A link that no
/// glob goes through is no matter, nor is one that stays in the project.
#[test]
fn a_link_that_leads_outside_leaves_no_result() {
    let r = repo(false, r#"{"a.test.mjs":["local/**/*.txt"]}"#);
    let out = r.root.with_file_name("out");
    fs::create_dir(&out).unwrap();
    fs::write(out.join("c.txt"), "good").unwrap();
    symlink("../../out", r.root.join("local/deep")).unwrap();
    all(&r, 3);
    let status = r.cli(&["status", "--wait", "5000", "a.test.mjs"], 3);
    assert!(status.contains("local/deep leads outside"), "{status}");
    r.cli(&["status", "--wait", "5000", "b.test.mjs"], 0);
    fs::write(out.join("c.txt"), "bad").unwrap();
    assert!(all(&r, 1).contains("ouch"));
    r.stop();
    fs::write(out.join("c.txt"), "good").unwrap();
    all(&r, 3);

    fs::remove_file(r.root.join("local/deep")).unwrap();
    for (link, to, code) in [
        ("b.txt", "../../out/c.txt", 3),
        ("b.log", "../../out/c.txt", 0),
        ("deep", ".", 0),
    ] {
        let link = r.root.join("local").join(link);
        symlink(to, &link).unwrap();
        all(&r, code);
        fs::remove_file(link).unwrap();
    }
}
