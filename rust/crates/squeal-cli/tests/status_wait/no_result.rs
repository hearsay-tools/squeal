//! The status lists 20 test files without a result. A named one behind them
//! has a reason too (032-1021, #392).
use super::{Repo, readers::readers_with};
use std::fs;

#[test]
#[ignore = "requires pnpm install"]
fn a_named_file_says_why_it_has_no_result_also_behind_the_listed_ones() {
    let r = Repo::new();
    let config =
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#;
    readers_with(&r, 0, 0, config);
    // No key holds what is in the folder `.git`, so none of them is saved.
    for i in 10..32 {
        let body = "import {it} from 'vitest';import fs from 'node:fs';it('x',()=>{fs.readdirSync('.git')});\n";
        fs::write(r.root.join(format!("g{i}.test.mjs")), body).unwrap();
    }
    r.run(&["status", "--wait=60000", "."], 3);
    for name in ["g10.test.mjs", "g31.test.mjs"] {
        let v = r.status(&[name], 3);
        let reason = v["selection"]["testFiles"][0]["reason"].as_str().unwrap();
        let why = "no result: 3 runs in a row looked at names in .git that no key holds";
        assert!(reason.starts_with(why), "{name}: {reason}");
    }
}
