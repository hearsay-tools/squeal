//! 032-880: a file that a test looks for in a nested repository, and that is not
//! there, is an input of that test too: once it comes, the old result is no
//! longer the result.
use super::{
    nested_repository::{D, git, run},
    repo::Repo,
};
use std::fs;

const LOOK: &str = "const n='opt.mjs',y=(await import('./sub/'+n).catch(()=>({default:1}))).default;test('nested',()=>{if(y!==1)throw Error('ouch')});";
/// `./sub/two` is `two.json` as long as nothing goes before it.
const SHORT: &str = "import y from './sub/two';test('nested',()=>{if(y!==1)throw Error('ouch')});";

fn repo(vitest: bool, body: &str) -> Repo {
    let r = Repo::new();
    if vitest {
        r.only_vitest("globals:false", "");
    } else {
        let config = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}]}"#;
        r.put("squeal.config.json", config);
    }
    let from = if vitest { "vitest" } else { "node:test" };
    r.put(D, &format!("import {{test}} from '{from}';{body}"));
    r.put(".gitignore", "sub/\nnode_modules\n");
    git(&r, &r.root, &["add", "."]);
    git(&r, &r.root, &["commit", "-qm", "all"]);
    fs::create_dir(r.root.join("sub")).unwrap();
    git(&r, &r.root, &["init", "-q", "sub"]);
    r.put("sub/x.mjs", "export default 1;");
    r.put("sub/two.json", "1");
    r
}
fn comes_and_goes(r: &Repo, file: &str) {
    for stopped in [false, true] {
        run(r, &r.root, 0);
        if stopped {
            r.stop();
        }
        r.put(file, "export default 2;");
        run(r, &r.root, 1);
        if stopped {
            r.stop();
        }
        fs::remove_file(r.root.join(file)).unwrap();
    }
    run(r, &r.root, 0);
}

#[test]
fn a_file_that_a_test_looked_for_in_a_nested_repository_comes_and_goes() {
    let r = repo(false, &format!("import './sub/x.mjs';{LOOK}"));
    comes_and_goes(&r, "sub/opt.mjs");
    // The other worktree has the same files but for the one that came.
    let two = r.root.with_file_name("two");
    git(
        &r,
        &r.root,
        &["worktree", "add", "-q", "--detach", "../two"],
    );
    fs::create_dir(two.join("sub")).unwrap();
    git(&r, &two, &["init", "-q", "sub"]);
    fs::write(two.join("sub/x.mjs"), "export default 1;").unwrap();
    fs::write(two.join("sub/opt.mjs"), "export default 2;").unwrap();
    run(&r, &two, 1);
    run(&r, &r.root, 0);
}
#[test]
#[ignore = "requires pnpm install"]
fn vitest_sees_a_file_come_that_a_test_looked_for_in_a_nested_repository() {
    comes_and_goes(&repo(true, LOOK), "sub/opt.mjs");
}
#[test]
#[ignore = "requires pnpm install"]
fn a_file_that_goes_before_the_imported_one_in_a_nested_repository_counts() {
    comes_and_goes(&repo(true, SHORT), "sub/two.js");
}
