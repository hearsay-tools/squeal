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
