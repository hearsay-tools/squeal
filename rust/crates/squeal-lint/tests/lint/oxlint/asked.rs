//! 032-1225: the real preload, in a stand-in for oxlint that runs in Node.
use super::*;

#[test]
fn a_stat_of_the_js_side_is_told_of_but_is_no_read() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap().join("repo");
    let package = root.join("node_modules/oxlint");
    fs::create_dir_all(&package).unwrap();
    fs::write(
        package.join("package.json"),
        r#"{"version":"1.65.0","bin":"cli.mjs"}"#,
    )
    .unwrap();
    // As oxlint loads a plugin: a module of the project.
    fs::write(
        package.join("cli.mjs"),
        "await import('../../plugin.mjs');
         console.log(process.argv.includes('--print-config') ? '{\"jsPlugins\":[\"./plugin.mjs\"]}'
           : '{\"number_of_files\":1,\"diagnostics\":[]}');",
    )
    .unwrap();
    fs::write(
        root.join("plugin.mjs"),
        "import fs, { statSync } from 'node:fs'; import { lstat, stat } from 'node:fs/promises'; import { promisify } from 'node:util';
         statSync('one.txt'); fs.lstatSync('link.txt'); fs.readFileSync('read.txt');
         await stat(new URL('two.txt', import.meta.url)); await lstat('sub');
         await new Promise((done) => fs.stat('missing.txt', done));
         if (await promisify(fs.exists)('no.txt') || !fs.realpathSync.native('.')) throw Error('broken');",
    )
    .unwrap();
    for name in ["one.txt", "two.txt", "read.txt", "target.txt", "a.js"] {
        fs::write(root.join(name), "1").unwrap();
    }
    fs::create_dir(root.join("sub")).unwrap();
    std::os::unix::fs::symlink("target.txt", root.join("link.txt")).unwrap();
    let config = r#"{"jsPlugins":["./plugin.mjs"]}"#;
    fs::write(root.join(".oxlintrc.json"), config).unwrap();
    let mut ox = provider(&root);
    ox.open(ObjectFormat::Sha1).unwrap();
    let report = ox.lint(&[file("a.js", "1")]).unwrap();
    let clean = matches!(&report.results["a.js"], LintFileResult::Findings(f) if f.is_empty());
    assert!(clean, "{report:?}");
    let asked = ox.asked();
    for path in [
        "link.txt",
        "missing.txt",
        "one.txt",
        "sub",
        "target.txt",
        "two.txt",
    ] {
        assert!(asked.contains(path), "{path} of {asked:?}");
    }
    assert!(!asked.contains("a.js"), "{asked:?}");
    let held: Vec<_> = report.environment.held.keys().collect();
    assert_eq!(held, [".oxlintrc.json", "plugin.mjs", "read.txt"]);
}

/// Then oxlint is asked which files it takes, and in that run no rule runs.
#[test]
fn a_stat_of_a_rule_is_told_of_when_a_file_of_the_call_is_ignored() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap().join("repo");
    let package = root.join("node_modules/oxlint");
    fs::create_dir_all(&package).unwrap();
    fs::write(
        package.join("package.json"),
        r#"{"version":"1.65.0","bin":"cli.mjs"}"#,
    )
    .unwrap();
    fs::write(
        package.join("cli.mjs"),
        "const { rule } = await import('../../plugin.mjs');
         const ran = (kind) => process.argv.includes(kind);
         if (ran('--print-config')) console.log('{\"jsPlugins\":[\"./plugin.mjs\"]}');
         else if (ran('--debug')) console.log('a.js');
         else { rule(); console.log('{\"number_of_files\":1,\"diagnostics\":[]}'); }",
    )
    .unwrap();
    fs::write(
        root.join("plugin.mjs"),
        "import { readFileSync, statSync } from 'node:fs';
         export const rule = () => { statSync('one.txt'); readFileSync('read.txt'); };",
    )
    .unwrap();
    for name in ["one.txt", "read.txt", "a.js", "gen.js"] {
        fs::write(root.join(name), "1").unwrap();
    }
    let config = r#"{"jsPlugins":["./plugin.mjs"],"ignorePatterns":["gen*"]}"#;
    fs::write(root.join(".oxlintrc.json"), config).unwrap();
    let mut ox = provider(&root);
    ox.open(ObjectFormat::Sha1).unwrap();
    let report = ox.lint(&[file("a.js", "1"), file("gen.js", "1")]).unwrap();
    let clean = matches!(&report.results["a.js"], LintFileResult::Findings(f) if f.is_empty());
    assert!(clean, "{report:?}");
    let ignored = matches!(&report.results["gen.js"], LintFileResult::Unknown { unknown, .. } if unknown.contains("does not lint"));
    assert!(ignored, "{report:?}");
    let asked = ox.asked();
    assert!(asked.contains("one.txt"), "{asked:?}");
    let held: Vec<_> = report.environment.held.keys().collect();
    assert_eq!(held, [".oxlintrc.json", "plugin.mjs", "read.txt"]);
}
