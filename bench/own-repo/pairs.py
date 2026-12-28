# file, right, broken, the test that must notice, a part of its name; how many test files reach the file by imports
PAIRS = {
    'few-1': ('src/core/lint/provider/lookup.ts', '[...list, flag].join(",")', '[...list, flag].join(";")', 'test/lint/provider/lookup.test.ts', 'adds the flag once to the daemon', 1),
    'one': ('test/lint/provider/pnpm.test.ts', 'pnpmShimPaths(npm)).toEqual([])', 'pnpmShimPaths(npm)).toEqual([1])', 'test/lint/provider/pnpm.test.ts', 'none for ESLint installed by npm', 1),
    'some-1': ('src/harness/opencode/parts.ts', '.startsWith("prt")', '.startsWith("prx")', 'test/harness/opencode/parts.test.ts', 'is a fresh id when that already sorts last', 13),
    'some-2': ('src/harness/codex/output.ts', '{ decision: "block",', '{ decision: "blocked",', 'test/harness/codex/output.test.ts', 'puts context, a denial and a block where Codex reads them', 67),
}
