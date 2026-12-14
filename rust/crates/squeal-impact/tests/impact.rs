// Consolidated `squeal-impact` integration tests (row 032-283).
use squeal_graph::barrel::is_barrel;

#[test]
fn a_barrel_requires_a_facade_with_a_value_dependency() {
    for ext in ["ts", "mts", "cts", "js", "mjs", "cjs", "jsx", "tsx"] {
        for source in [
            "export * from './x'",
            "export { x } from './x'",
            "import './x'",
            "import {x} from './x'; export {x}",
        ] {
            assert!(is_barrel(source, &format!("a.{ext}")), "{ext}: {source}");
        }
    }
    for source in [
        "",
        "export type { T } from './x'",
        "import type {T} from './x'",
        "export * from './x'; init()",
        "import './x'; export const x = 1",
        "import './x'; @",
        "import('./x')",
    ] {
        assert!(!is_barrel(source, "a.ts"), "{source}");
    }
    assert!(!is_barrel("export * from './x'", "a.mtsx"));
}
