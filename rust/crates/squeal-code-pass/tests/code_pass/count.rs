use squeal_code_pass::count::{Language, count_file};
use squeal_json::{Value, array, to_string};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

#[test]
fn offsets_names_and_decision_order() {
    let file = count_file(
        "/*🦀ż*/ const ż = (x=1)=>x?.f?.() && x || x;",
        Language::Typescript,
        None,
    );
    let f = &file.functions[0];
    assert_eq!(f.qualified_name, "ż");
    assert_eq!(f.range.start_column, 19);
    assert_eq!(f.complexity, 6);
    assert_eq!(
        to_string(&f.decisions.clone().into()),
        r#"{"default":1,"optional-chain":2,"logical":2}"#
    );
}

#[test]
fn live_counter_oracle() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    // The Rust-only CI matrix has no JS dependencies. Native regression tests still run there.
    if !repo.join("node_modules/tsx").exists() {
        eprintln!("live oracle needs pnpm install");
        return;
    }
    let mut fixtures = vec![
        ("a.ts", "export type * from 'a'; export type * as B from 'b';".to_owned()),
        ("a.tsx", "/*🦀*/ const Café=({x=1})=><p>{x ? x : '🥲'}</p>".into()),
        ("a.js", "const s='a\0b'; const ż = x=>x?.f?.() ?? x;".into()),
        ("a.py", "s='a\0b'\ndef x(): pass".into()),
        ("a.mts", "const f=()=>g<typeof import('ż🚀')>(); const ż = ()=>import('🦀')".into()),
        ("a.cts", "let a:import ('ż🦀').T[]; let b: keyof import('🦀'); const f=()=> a || b;".into()),
        ("a.cjs", r#"const f=()=>String.raw`🦀\x \u \u{1} \\x ${a&&b}`"#.into()),
        ("a.jsx", r#"const f=()=>tag`\x`; const g=()=>`\u`; const h='\x';"#.into()),
        ("a.js", "const f=()=>1; function broken( { if(true) {}".into()),
        ("a.ts", "const a = 'import(\"'; function x(){return 1} const b='\")';".into()),
        ("a.ts", "class A { 'ż🦀'(){ return new Promise(x=>x()) } cb=()=>0; static {f(()=>0)} }".into()),
        ("a.ts", "function f(cb=()=>1){ const c=class {x=a&&b; m(){} }; xs.map(x=>x); xs.map(x=>x); return (x=>x) as F }".into()),
        ("a.py", "class Ć:\n def f(self, x=a or b):\n  assert a and b\n  match x:\n   case 1: return '🚀'\n   case y if y: return lambda: a or b\n   case _: pass\n  return [x for x in a if b]\n".into()),
        ("a.py", "def f():\n try: pass\n except* ValueError: pass\n else: pass\n for x in y: pass\n else: pass\n".into()),
        ("a.py", "def broken(:\n pass\ndef café(): return '🦀'\n".into()),
    ];
    fixtures.push((
        "a.ts",
        r#"interface I { a: import("m🦀").T[]; b?: import("ż").T<U>; c: import("m").T.U["k"] }
       const after=()=>a ?? 1;"#
            .into(),
    ));
    fixtures.push((
        "a.ts",
        "const f=()=>{ let ż = '🌸'; return ż < unique.length +; };".into(),
    ));
    fixtures.push((
        "a.js",
        "function* f({x=2}) { x ??= 4; do { yield x } while (x--); try {} catch {} }".into(),
    ));
    fixtures.push((
        "a.ts",
        "/*🦀*/ function f(){ let a='鍋'; return a &&".into(),
    ));
    fixtures.push((
        "a.py",
        "def f():\r\n if x: return '🚀'\r\n elif y: return 'ż'\r\n".into(),
    ));
    for word in [
        "unique", "keyof", "infer", "abstract", "never", "unknown", "readonly",
    ] {
        for suffix in ["", ".b", "[0]", "()", "`x`", " ? 1 : 2"] {
            fixtures.push((
                "a.ts",
                format!("function f(a) {{ return a < {word}{suffix}; }}"),
            ));
        }
        fixtures.push((
            "a.ts",
            format!("function f(i){{while(i < {word}[0]) i++; return i < {word}()}}"),
        ));
    }
    for path in [
        "test/fixtures/pytest/ast_graph.py",
        "src/core/lint/provider/oxlint/configs.ts",
        "src/core/code/count/parser.ts",
        "src/core/code/count/walk.ts",
        "src/core/code/count/typescript.ts",
        "src/core/code/count/python.ts",
    ] {
        fixtures.push((path, std::fs::read_to_string(repo.join(path)).unwrap()));
    }
    let input = fixtures
        .iter()
        .map(|(path, text)| array![Language::of(path).unwrap().as_str(), text])
        .collect::<Vec<_>>();
    let mut child=Command::new("node").current_dir(repo).args(["--import","tsx","--input-type=module","-e",r#"
        import { countFile } from './src/core/code/count/index.ts';
        import { readFileSync } from 'node:fs';
        for (const [language,text] of JSON.parse(readFileSync(0,'utf8'))) console.log(JSON.stringify(await countFile(text,language)));
    "#]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(to_string(&Value::Array(input)).as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let lines = String::from_utf8(output.stdout).unwrap();
    assert_eq!(lines.lines().count(), fixtures.len());
    for ((path, text), line) in fixtures.iter().zip(lines.lines()) {
        let result = count_file(text, Language::of(path).unwrap(), None);
        assert_eq!(to_string(&result.json()), line, "{path}: {text}");
    }
    eprintln!("{} live countFile comparisons", fixtures.len());
}

#[test]
fn tsx_recovery_keeps_original_hash_and_utf16_width() {
    let source = "export type * from 'a'; export type * as B from 'b';\nconst n='\0'; const f=()=>{ const x:import('ż🦀').T[]=[]; return tag`\\x \\u` || a < unique.length; };";
    let result = count_file(source, Language::Typescript, None);
    assert!(result.errors.is_empty());
    let f = &result.functions[0];
    assert_eq!(f.body_hash, "93d51746be2f2369");
    assert_eq!((f.range.start_column, f.range.end_column), (22, 99));
    assert_eq!(f.complexity, 2);
    assert!(
        !count_file(r#"const f=()=>`\x`"#, Language::Javascript, None)
            .errors
            .is_empty()
    );
}

#[test]
fn python_capture_assert_lambda_and_raw_nul() {
    let source = "class Ć:\n def f(self, x=a or b):\n  assert a and b\n  match x:\n   case 1: return '🚀'\n   case y if y: return lambda: a or b\n   case _: pass\n  return [x for x in a if b]\n";
    let result = count_file(source, Language::Python, None);
    assert_eq!(result.functions.len(), 1);
    let f = &result.functions[0];
    assert_eq!(f.qualified_name, "Ć.f");
    assert_eq!(f.complexity, 7);
    assert_eq!(
        to_string(&f.decisions.clone().into()),
        r#"{"assert":1,"case":2,"logical":1,"comprehension":2}"#
    );
    let bad = count_file("s='a\0b'\ndef x(): pass", Language::Python, None);
    assert!(bad.functions.is_empty());
    assert_eq!(bad.errors[0].end_column, 9);
}
