//! 032-1421: a test file that is deleted and made again at its path. The runner
//! host held "imports nothing" for it until it had run, so a wait for its source
//! ended with the pass of the others.
use super::*;

#[test]
fn a_wait_for_a_source_waits_for_a_test_that_came_back() {
    let r = Repo::new();
    let put = |name: &str, text: &str| fs::write(r.root.join(name), text).unwrap();
    let test = |body: &str| {
        format!("import test from 'node:test'; import './lib.mjs'; test('t',async()=>{{{body}}});")
    };
    let wait = |ms: &str, code| r.status(&["--wait", ms, "lib.mjs"], code)["selection"].clone();
    let files = |v: &Value| v["testFiles"].as_array().unwrap().len();
    put("lib.mjs", "export const x = 1;");
    put("stays.test.mjs", &test(""));
    put("back.test.mjs", &test(""));
    let mut child = r.start();
    r.run(&["run", "--all", "--wait"], 0);
    assert_eq!(files(&wait("20000", 0)), 2);

    fs::remove_file(r.root.join("back.test.mjs")).unwrap();
    assert_eq!(files(&wait("20000", 0)), 1);

    // It fails, and not before this test says so.
    let go = r.home.join("go");
    let held = "const {existsSync}=await import('node:fs'); const end=Date.now()+30000;
        while(!existsSync(process.env.HOME+'/go')&&Date.now()<end)await new Promise(r=>setTimeout(r,20));
        throw Error('came back');";
    put("back.test.mjs", &test(held));
    let open = wait("3000", 3);
    assert_eq!(open["result"], "none", "{open}");
    assert_eq!(files(&open), 2, "{open}");
    fs::write(go, "").unwrap();
    assert_eq!(wait("20000", 1)["result"], "fail");
    r.stop();
    assert!(child.wait().unwrap().success());
}
