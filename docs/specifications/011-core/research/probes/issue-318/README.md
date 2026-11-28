# Issue 318 probes

Throwaway source-only probes. No daemon, test runner, coverage collection or stores.
Run from the repository root with existing dependencies:

```sh
timeout 60s pnpm exec tsx docs/specifications/011-core/research/probes/issue-318/count.ts
```

Counts newline bytes like `wc -l` over `rg --files src`, then calls the source
counter directly on TypeScript/JavaScript files. Esbuild's syntax parser is
an independent comparison only for files the counter reports as erroneous.
