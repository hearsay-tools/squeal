use super::*;

// 032-614: Vite keeps what a tsconfig said until it starts again. The aliases of a
// project can stand in the tsconfig or in a file of any name that it extends.

const FOLLOWED: &str =
    "import {it} from 'vitest'; import n from '~n'; it('n',()=>{if(n!==1)throw Error('two')});";

fn aliases(to: &str) -> String {
    format!(r#"{{"compilerOptions":{{"paths":{{"~n":["./{to}.ts"]}}}}}}"#)
}

/// Edits `edited`, which leads `~n` to the other file.
fn leads(name: &str, tsconfigs: &[(&str, &str)], edited: &str) {
    let t = Scratch::new(name);
    install(&t);
    t.write("squeal.config.json", r#"{"coverage":{"enabled":false}}"#);
    t.write(
        "vitest.config.mjs",
        "export default {resolve:{tsconfigPaths:true},test:{cache:false,include:['*.test.ts']}};",
    );
    for (path, text) in tsconfigs {
        t.write(path, text);
    }
    t.write(edited, &aliases("one"));
    t.write("one.ts", "export default 1;");
    t.write("two.ts", "export default 2;");
    t.write("a.test.ts", FOLLOWED);
    t.write("b.test.ts", "import {it} from 'vitest'; it('b',()=>{});");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    busy::ready(&mut e);
    let key = |e: &WorktreeEngine| e.status().files[0].key.clone();
    let (before, first) = (e.status().revision, key(&e));
    t.write(edited, &aliases("two"));
    // Until the runner has answered, no pass is known to hold.
    assert!(!e.confirm_inputs(1000).unwrap());
    let whole = e.pending_withdrawal().is_none();
    busy::settle(&mut e, before);
    assert_ne!(key(&e), first, "{name}");
    kept_walks::assert_true(&t, e);
    assert!(whole, "{name}");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edited_tsconfig_leads_its_aliases_elsewhere() {
    leads("tsconfig", &[], "tsconfig.json");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edited_base_of_any_name_leads_the_aliases_elsewhere() {
    let middle = ("shared.json", r#"{"extends":"./strict"}"#);
    let tsconfig = ("tsconfig.json", r#"{"extends":["./shared.json"]}"#);
    leads("tsconfig-base", &[middle, tsconfig], "strict.json");
}

/// A test can read it, and nothing else says of an import.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn another_json_file_costs_only_the_walks_that_name_it() {
    let t = Scratch::new("json");
    t.write("tsconfig.json", "{}");
    t.write("n.json", "1");
    t.write("n.mjs", "export {default} from './n.json';");
    let mut e = vitest(&t);
    let before = e.status().revision;
    t.write("n.json", "2");
    busy::settle(&mut e, before);
    assert_eq!(calls(&t), ["a.test.mjs"]);
    e.shutdown().unwrap();
}

/// Nobody can follow this one, but git shows it only as it is not ignored (032-701).
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_installed_tsconfig_that_git_shows_leads_nothing() {
    let t = Scratch::new("json-open");
    fs::create_dir_all(t.0.join("repo/sub/node_modules/p")).unwrap();
    t.write("sub/.gitignore", "!node_modules/\n");
    t.write(
        "sub/node_modules/p/tsconfig.json",
        r#"{"extends":"./gone"}"#,
    );
    t.write("n.json", "1");
    t.write("n.mjs", "export {default} from './n.json';");
    let mut e = vitest(&t);
    let before = e.status().revision;
    t.write("n.json", "2");
    busy::settle(&mut e, before);
    assert_eq!(calls(&t), ["a.test.mjs"]);
    e.shutdown().unwrap();
}
