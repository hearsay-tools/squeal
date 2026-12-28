//! 032-1096. No test imports an env file, but each test of the project has it.
//! A wait that names one must not say that no test reads it.
use super::*;

#[test]
#[ignore = "requires pnpm install"]
fn a_wait_for_an_env_file_is_a_wait_for_the_tests_of_its_project() {
    let r = Repo::new();
    readers(&r, 1, 0);
    fs::write(r.root.join(".gitignore"), "node_modules/\n.env.local\n").unwrap();
    let test = "import {expect,it} from 'vitest';it('word',()=>expect(import.meta.env.VITE_WORD??'none').toBe('none'));\n";
    fs::write(r.root.join("word.test.mjs"), test).unwrap();
    r.status(&["--wait=60000", "word.test.mjs"], 0);
    for name in [".env", ".env.local"] {
        for (text, code, result) in [
            (Some("VITE_WORD=one\n"), 1, "fail"),
            (Some("VITE_WORD=none\n"), 0, "pass"),
            (Some("VITE_WORD=two\n"), 1, "fail"),
            (None, 0, "pass"),
        ] {
            match text {
                Some(text) => fs::write(r.root.join(name), text).unwrap(),
                None => fs::remove_file(r.root.join(name)).unwrap(),
            }
            let v = r.status(&["--wait=60000", name], code);
            let sel = &v["selection"];
            assert_eq!(sel["outcome"], "settled", "{name} {text:?}: {sel}");
            assert_eq!(sel["result"], result, "{name} {text:?}: {sel}");
            assert_eq!(sel["verdict"]["testFiles"].as_i64(), Some(3), "{sel}");
        }
    }
    // One of another mode is no file of this project.
    fs::write(r.root.join(".env.staging"), "VITE_WORD=one\n").unwrap();
    let v = r.status(&["--wait=60000", ".env.staging"], 3);
    assert_eq!(v["selection"]["unmatched"][0], ".env.staging", "{v}");
}
