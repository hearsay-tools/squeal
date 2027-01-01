//! 032-1347. The record leaves out a file that an import of the test names.
//! When that import goes, the next run has to report each other read of it
//! again. node:test and pytest report no such read at all, so there a file
//! that only the code of a test opens has to be among the `inputs`.
use super::*;

/// The test reads `raw.js`, which its helper imports too. The import goes,
/// the test passes again, and then an edit of the file makes it fail.
fn a_read_counts_without_its_import(vitest: bool) {
    let (ext, config, runner) = if vitest {
        ("mjs", "vitest.config.mjs", "")
    } else {
        let own = r#""jest":[{"name":"app","config":"jest.config.js"}],"#;
        ("js", "jest.config.js", own)
    };
    let repo = Repo::init(|root| {
        let write = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
        write(".gitignore", "node_modules\n");
        fs::create_dir(root.join("node_modules")).unwrap();
        if vitest {
            let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
            symlink(
                own.canonicalize().unwrap(),
                root.join("node_modules/vitest"),
            )
            .unwrap();
            write("package.json", r#"{"type":"module"}"#);
            write(
                config,
                "export default {test:{cache:false,include:['*.test.mjs']}};",
            );
            write("helper.mjs", "import './raw.js';\n");
            write(
                "x.test.mjs",
                "import {test} from 'vitest';\nimport {readFileSync} from 'node:fs';\nimport './helper.mjs';\n\
                 test('works',()=>{if(!readFileSync('raw.js','utf8').includes('1'))throw Error('red')});\n",
            );
        } else {
            let jest = paid::jest(root.parent().unwrap());
            symlink(jest, root.join("node_modules/jest")).unwrap();
            write("package.json", r#"{"name":"kit","private":true}"#);
            write(
                config,
                "module.exports={testEnvironment:'node',testMatch:['<rootDir>/*.test.js']};",
            );
            write("helper.js", "require('./raw');\n");
            write(
                "x.test.js",
                "require('./helper');\n\
                 test('works',()=>{if(!require('fs').readFileSync('raw.js','utf8').includes('1'))throw Error('red')});\n",
            );
        }
        write("raw.js", "globalThis.raw = 1;\n");
        write(
            "squeal.config.json",
            &format!(
                r#"{{{runner}"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
            ),
        );
    });
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let with = current(&h, None);
    fs::write(repo.root.join(format!("helper.{ext}")), "").unwrap();
    let without = current(&h, Some(&with));
    fs::write(repo.root.join("raw.js"), "globalThis.raw = 2;\n").unwrap();
    let edited = current(&h, Some(&without));
    end_all([h]);
    assert_eq!([&with, &without, &edited].map(failed), [false, false, true]);
}

#[test]
#[ignore = "requires paired Node executables"]
fn jest_reports_a_read_again_when_its_import_goes() {
    a_read_counts_without_its_import(false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn vitest_reports_a_read_again_when_its_import_goes() {
    a_read_counts_without_its_import(true);
}
