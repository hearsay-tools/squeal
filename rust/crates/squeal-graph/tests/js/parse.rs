use squeal_graph::js::{SpecifierKind::*, parse_module};

#[test]
fn values_not_types_and_nested_dynamic_imports() {
    let parsed = parse_module(
        r#"
        import type {T} from 'types'; export type {T} from 'types';
        import {type as Value} from 'value'; export * from 'barrel';
        type U = import('other').U;
        async function f() { await import('dynamic'); return import(`./lib/${name}.js`); }
        require('./cjs');
    "#,
        "m.ts",
    );
    assert_eq!(parsed.incomplete, Vec::<String>::new());
    assert_eq!(
        parsed
            .specifiers
            .iter()
            .map(|s| (s.specifier.as_str(), s.kind))
            .collect::<Vec<_>>(),
        [
            ("value", Import),
            ("barrel", Import),
            ("dynamic", Dynamic),
            ("./lib/*.js", Glob),
            ("./cjs", Require),
        ]
    );
}

#[test]
fn computed_only_in_code_including_template_substitutions() {
    let parsed = parse_module(
        r#"// require(x) and createRequire
const a = 'require(x)'; /* require(y) */ const b = /require(x)/;
const c = `${require(name)}`;
const d = 1 / 2; const e = require(name);
'😀'; import(expr);
// require('conservative')
"#,
        "m.ts",
    );
    assert_eq!(
        parsed.incomplete,
        [
            "import() with a computed specifier at m.ts:5:7",
            "require() with a computed specifier at m.ts:3:14",
            "require() with a computed specifier at m.ts:4:28"
        ]
    );
    assert_eq!(parsed.specifiers[0].specifier, "conservative");
    assert!(parsed.unnamed);
}

#[test]
fn manual_resolution_is_not_a_module_load() {
    for code in [
        "require.resolve('ext')",
        "import.meta.resolve('./x.js')",
        "createRequire(url)",
        "process.getBuiltinModule(name)",
    ] {
        let p = parse_module(code, "m.mjs");
        assert!(p.unnamed, "{code}");
        assert!(p.incomplete.is_empty());
        assert!(p.specifiers.is_empty());
    }
    let p = parse_module(
        "require.resolve('./file'); process.getBuiltinModule('fs');process.getBuiltinModule('node:module')",
        "m.mjs",
    );
    assert!(!p.unnamed);
    assert_eq!(
        p.specifiers
            .iter()
            .map(|s| s.specifier.as_str())
            .collect::<Vec<_>>(),
        ["node:fs", "node:module"]
    );
}

#[test]
fn syntax_error_carries_the_module_name() {
    let p = parse_module("import {", "broken.ts");
    assert!(p.unnamed);
    assert_eq!(
        p.incomplete,
        ["broken.ts does not parse as a module: Parse error broken.ts:1:9"]
    );
}

#[test]
fn inline_type_records_are_kept_and_jsx_and_division_do_not_hide_values() {
    let source = r#"
        import { type T } from './inline';
        export { type U } from './reexport';
        export type * from './type-only';
        import { type as Value } from './value';
        const el = <div v={Value} />;
        const d = { valueOf: () => 8 } / require('./cjs') / 2;
        const e = ({return: 8}).return / Value / 2;
        export const f = () => import(`./sub.js`);
    "#;
    let parsed = parse_module(source, "test.tsx");
    assert!(parsed.incomplete.is_empty(), "{parsed:?}");
    assert_eq!(
        parsed
            .specifiers
            .iter()
            .map(|s| s.specifier.as_str())
            .collect::<Vec<_>>(),
        ["./inline", "./reexport", "./value", "./sub.js", "./cjs"]
    );
}

#[test]
fn unfinished_initializer_keeps_known_imports_without_a_lexer_error() {
    use super::*;
    let t = tree(&[
        ("package.json", r#"{"type":"module"}"#),
        ("t.ts", "import './x.js';"),
        ("x.ts", ""),
    ]);
    let open = || Graph::new(t.path(), ".", TSX, &["t.ts"]).unwrap();
    let mut graph = open();
    write(t.path(), "t.ts", r#"import "./x.js"; const a="#);
    graph.invalidate(&[changed("t.ts", Change::Change)]);
    for graph in [graph, open()] {
        let closure = graph.closure("t.ts").unwrap();
        assert_eq!(closure.paths, ["package.json", "t.ts", "x.ts"]);
        assert!(closure.complete && closure.incomplete.is_empty());
        assert_eq!(graph.affected(&["x.ts"]).direct, ["t.ts"]);
    }
}

#[test]
fn syntax_recovery_scans_both_sides_of_an_error_and_only_code_for_computed_calls() {
    let source = r#"import './x.js'; const a=; export {v} from './bar'; export * from './all';
// import('fake'); require(fake)
const s="import('no')"; /require(fake)/; import('./d'); require('./r');
'😀'; import(expr); require(other);"#;
    let p = parse_module(source, "t.ts");
    assert_eq!(
        p.specifiers
            .iter()
            .map(|s| (s.specifier.as_str(), s.kind))
            .collect::<Vec<_>>(),
        [
            ("./x.js", Import),
            ("./bar", Import),
            ("./all", Import),
            ("./d", Dynamic),
            ("./r", Require),
        ]
    );
    assert!(p.unnamed);
    assert_eq!(
        p.incomplete,
        [
            "import() with a computed specifier at t.ts:4:7",
            "require() with a computed specifier at t.ts:4:21",
        ]
    );
}

#[test]
fn lexer_errors_discard_module_records_but_keep_the_require_scan() {
    for (tail, position) in [
        ("import {", "2:25"),
        ("import {x}", "2:31"),
        ("import x from", "2:29"),
        ("import {x} from", "2:32"),
        ("const a=(", "1:1"),
        ("const a=\"", "2:26"),
        ("const a=)", "2:25"),
    ] {
        let source = format!("import './x.js'; require('./r');\nrequire(value); {tail}");
        let p = parse_module(&source, "t.ts");
        assert!(p.unnamed);
        assert_eq!(
            p.incomplete,
            [
                format!("t.ts does not parse as a module: Parse error t.ts:{position}"),
                "require() with a computed specifier at t.ts:2:1".to_owned(),
            ],
            "{tail}"
        );
        assert_eq!(p.specifiers.len(), 1);
        assert_eq!(
            (p.specifiers[0].specifier.as_str(), p.specifiers[0].kind),
            ("./r", Require)
        );
    }
}

#[test]
fn recovery_excludes_types_but_walks_template_substitutions() {
    let source = r#"const a=; import type {T} from "./types"; export type * from "./types";
type U=import("./types").U; import(`./lib/${name}.js`);
const text=`require(fake) ${require(real)} ${import("./real").then(f)}`;
type V = import("./more"); import(expr).catch(g);"#;
    let p = parse_module(source, "t.ts");
    assert_eq!(
        p.specifiers
            .iter()
            .map(|s| (s.specifier.as_str(), s.kind))
            .collect::<Vec<_>>(),
        [("./lib/*.js", Glob), ("./real", Dynamic)]
    );
    assert_eq!(
        p.incomplete,
        [
            "import() with a computed specifier at t.ts:4:28",
            "require() with a computed specifier at t.ts:3:29"
        ]
    );
    assert!(p.unnamed);
}

#[test]
fn recovery_keeps_imports_before_self_closing_jsx_props() {
    for prop in ["id={id}", "{...props}", "id={id} {...props}"] {
        let src = format!(r#"import "./x.js"; export const view = <div {prop} />"#);
        let p = parse_module(&src, "facade.js");
        assert!(p.incomplete.is_empty(), "{p:?}");
        assert_eq!(p.specifiers.len(), 1);
        assert_eq!(p.specifiers[0].specifier, "./x.js");
    }
}

#[test]
fn recovery_keeps_computed_import_between_jsx_tags() {
    let p = parse_module(
        "export const view = <div id={id} />; import(expr); const c = <br />;",
        "facade.js",
    );
    assert_eq!(
        p.incomplete,
        ["import() with a computed specifier at facade.js:1:38"]
    );
}

#[test]
fn recovery_keeps_division_after_expressions() {
    for expr in [
        "{ if: 1 }",
        "function f() {}",
        "class C {}",
        "function() {}",
        "class {}",
        "async function* f(a = {}) {}",
        "class C extends Base {}",
    ] {
        let src = format!("const a=; const b = {expr} / import(expr) / 2;");
        let p = parse_module(&src, "t.ts");
        let column = src.find("import").unwrap() + 1;
        assert_eq!(
            p.incomplete,
            [format!(
                "import() with a computed specifier at t.ts:1:{column}"
            )],
            "{expr}"
        );
    }
}

#[test]
fn recovery_skips_real_regexes_after_statement_blocks() {
    for block in [
        "if (ok) {}",
        "while (f()) {}",
        "for (;;) {}",
        "function f() {}",
        "class C extends Base {}",
        "const prior = 1\nfunction f() {}",
        "export async function* f(a = {}) {}",
        "try {} catch {}",
        "{}",
    ] {
        let src = format!("const a=; import(real); {block} /import(fake)|require(fake)/.test(s);");
        let p = parse_module(&src, "t.ts");
        assert_eq!(
            p.incomplete,
            ["import() with a computed specifier at t.ts:1:11"],
            "{block}"
        );
    }
}

#[test]
fn commonjs_ranges_hide_calls_after_even_an_object_brace() {
    for call in ["require(expr)", "require.resolve(expr)"] {
        let src = format!("const a=; const b = {{ if: 1 }} / {call} / 2;");
        let p = parse_module(&src, "t.ts");
        assert!(
            !p.unnamed && p.incomplete.is_empty() && p.specifiers.is_empty(),
            "{call}: {p:?}"
        );
    }
}
