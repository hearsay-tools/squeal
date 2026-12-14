use squeal_graph::js::{ParsedModule, SpecifierKind, SpecifierKind::*, parse_module};

fn records(parsed: &ParsedModule) -> Vec<(&str, SpecifierKind)> {
    parsed
        .specifiers
        .iter()
        .map(|s| (s.specifier.as_str(), s.kind))
        .collect()
}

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
        records(&parsed),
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
    assert_eq!(records(&parsed), [("conservative", Require)]);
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
        records(&p),
        [("node:fs", Require), ("node:module", Require)]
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
        records(&parsed),
        [
            ("./inline", Import),
            ("./reexport", Import),
            ("./value", Import),
            ("./sub.js", Dynamic),
            ("./cjs", Require)
        ]
    );
}

#[test]
fn a_control_header_starts_a_regex_only_for_the_esm_scanner() {
    let p = parse_module("const a=; if (ok) /import(fake)|require(x)/;", "t.ts");
    assert_eq!(
        p.incomplete,
        ["require() with a computed specifier at t.ts:1:33"]
    );
    assert!(p.specifiers.is_empty() && p.unnamed);
}

#[test]
fn syntax_recovery_scans_both_sides_of_an_error_and_only_code_for_computed_calls() {
    let source = r#"import './x.js'; const a=; export {v} from './bar'; export * from './all';
// import('fake'); require(fake)
const s="import('no')"; /require(fake)/; import('./d'); require('./r');
'😀'; import(expr); require(other);"#;
    let p = parse_module(source, "t.ts");
    assert_eq!(
        records(&p),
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
        assert_eq!(records(&p), [("./r", Require)]);
    }
}

#[test]
fn recovery_excludes_types_but_walks_template_substitutions() {
    let source = r#"const a=; import type {T} from "./types"; export type * from "./types";
type U=import("./types").U; import(`./lib/${name}.js`);
const text=`require(fake) ${require(real)} ${import("./real").then(f)}`;
type V = import("./more"); import(expr).catch(g);"#;
    let p = parse_module(source, "t.ts");
    assert_eq!(records(&p), [("./lib/*.js", Glob), ("./real", Dynamic)]);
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
        assert_eq!(records(&p), [("./x.js", Import)]);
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

pub(super) const EXPRESSION_BODIES: &[&str] = &[
    "function f() {}",
    "class C {}",
    "function() {}",
    "class {}",
    "async function* f(a = {}) {}",
    "class C extends Base {}",
];

#[test]
fn recovery_distinguishes_object_division_from_function_and_class_bodies() {
    // parseModule (es-module-lexer 3.0.3) sees only the object division.
    let p = parse_module("const a=; const b = { if: 1 } / import(expr) / 2;", "t.ts");
    assert_eq!(
        p.incomplete,
        ["import() with a computed specifier at t.ts:1:33"]
    );
    assert!(p.unnamed);
    for expr in EXPRESSION_BODIES {
        let src = format!("const a=; const b = {expr} / import(expr) / 2;");
        let p = parse_module(&src, "t.ts");
        assert!(
            !p.unnamed && p.incomplete.is_empty() && p.specifiers.is_empty(),
            "{expr}: {p:?}"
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
        "foo()\n{}",
        "interface C {}",
        "export interface C {}",
        "interface C<T> extends D<{x:T}> { f(p:T):import(\"m\").T; }",
        "const fn = () => {}",
        "export default class /* anonymous */ {}",
        "declare namespace N { type M = import(\"m\").T; }",
        "foo() /* comment */ {}",
    ] {
        let src = format!("const a=; import(real); {block} /import(fake)|require(fake)/.test(s);");
        let p = parse_module(&src, "t.ts");
        assert!(p.specifiers.is_empty(), "{block}");
        assert_eq!(
            p.incomplete,
            ["import() with a computed specifier at t.ts:1:11"],
            "{block}"
        );
    }
}
