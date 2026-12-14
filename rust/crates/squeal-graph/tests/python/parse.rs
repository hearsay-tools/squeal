use squeal_graph::python::{ImportKind::*, parse_python};

#[test]
fn mixed_forms_preserve_lines_levels_names_and_order() {
    let source = include_str!("../../../../../test/fixtures/pytest/small/src/app/core.py");
    let p = parse_python(source);
    let imports: Vec<_> = p
        .imports
        .iter()
        .map(|i| {
            (
                i.kind,
                i.module.as_str(),
                i.level,
                i.names.join(","),
                i.line,
            )
        })
        .collect();
    assert_eq!(
        imports,
        [
            (From, "__future__", 0, "annotations".into(), 1),
            (Import, "importlib", 0, "".into(), 3),
            (From, "typing", 0, "TYPE_CHECKING".into(), 4),
            (From, "", 1, "helpers".into(), 6),
            (From, "util", 1, "helper_fn".into(), 7),
            (From, "app.util", 0, "strings".into(), 8),
            (Import, "app.util.numbers", 0, "".into(), 9),
            (From, "other", 0, "add".into(), 10),
            (From, "acme.ns", 0, "mod".into(), 11),
            (From, "app", 0, "fast_impl".into(), 18),
            (From, "app", 0, "slow_impl".into(), 20),
            (From, "app", 0, "lazy".into(), 24),
            (Dynamic, "app.dyn_literal", 0, "".into(), 29),
            (Dynamic, "app.dunder_literal", 0, "".into(), 30),
        ]
    );
    assert_eq!(p.computed, [35]);
    assert_eq!(p.error_line, None);
}

#[test]
fn skips_only_type_checking_bodies() {
    let p = parse_python(
        "import typing as t\nif t.TYPE_CHECKING:\n import a\nelif typing.TYPE_CHECKING:\n import b\nelse:\n import c\ndef f():\n if TYPE_CHECKING:\n  import d\n import e\n",
    );
    assert_eq!(
        p.imports
            .iter()
            .map(|i| i.module.as_str())
            .collect::<Vec<_>>(),
        ["typing", "c", "e"]
    );
}

#[test]
fn aliases_multiline_concatenation_star_and_computed() {
    let p = parse_python(
        "import a.b as ab, c\nfrom .. import (x,\n y as z)\nfrom ...p.q import *\ns='import nope'\n# import nope\nimportlib.import_module('lit' 'eral')\nimport_module(f'pkg.{name}')\n__import__(x)\n__import__('bad-name')",
    );
    assert_eq!(
        p.imports
            .iter()
            .map(|i| (i.module.as_str(), i.level, i.names.join(",")))
            .collect::<Vec<_>>(),
        [
            ("a.b", 0, "".into()),
            ("c", 0, "".into()),
            ("", 2, "x,y".into()),
            ("p.q", 3, "".into()),
            ("literal", 0, "".into())
        ]
    );
    assert_eq!(p.computed, [8, 9, 10]);
}

#[test]
fn plugins_only_at_module_level_last_literal_clears_computed() {
    let p = parse_python(
        "pytest_plugins = ['a.b','c']\npytest_plugins = ('x', other)\ndef f():\n pytest_plugins = 'z'",
    );
    assert_eq!(p.pytest_plugins, ["a.b", "c"]);
    assert_eq!(p.pytest_plugins_computed, Some(2));
    let p = parse_python("pytest_plugins = make()\npytest_plugins = ('a', 'b')");
    assert_eq!(p.pytest_plugins, ["a", "b"]);
    assert_eq!(p.pytest_plugins_computed, None);
    assert_eq!(
        parse_python("pytest_plugins = 'plug'").pytest_plugins,
        ["plug"]
    );
}

#[test]
fn reports_first_syntax_error_and_keeps_good_imports() {
    assert_eq!(parse_python(r#"x = f"{f"{1}"}""#).error_line, None);
    let p = parse_python("import a\ndef (:\n");
    assert_eq!(p.error_line, Some(2));
    assert_eq!(p.imports[0].module, "a");
}
