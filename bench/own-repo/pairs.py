# file, right, broken, the test that must notice, a part of its name; how many test files reach the file by imports
PAIRS = {
    'few-1': ('src/core/lint/provider/lookup.ts', '[...list, flag].join(",")', '[...list, flag].join(";")', 'test/lint/provider/lookup.test.ts', 'adds the flag once to the daemon', 1),
    'few-2': ('src/core/lint/provider/pnpm.ts', 'dirname(target), hoisted]', 'target, hoisted]', 'test/lint/provider/pnpm.test.ts', 'own folders, then the hoisted folder', 1),
    'some-1': ('src/harness/opencode/parts.ts', '.startsWith("prt")', '.startsWith("prx")', 'test/harness/opencode/parts.test.ts', 'is a fresh id when that already sorts last', 13),
    'some-2': ('src/harness/codex/output.ts', '{ decision: "block",', '{ decision: "blocked",', 'test/harness/codex/output.test.ts', 'puts context, a denial and a block where Codex reads them', 67),
    'many-1': ('src/core/store/paths.ts', '?.[1] ?? null', '?.[2] ?? null', 'test/store/paths.test.ts', "nothing for a waiter", 2508),
}
