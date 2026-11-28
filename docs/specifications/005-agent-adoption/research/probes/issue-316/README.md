# Issue 316 probe

Throwaway research fixture, not a product test. Run from the repository root:

```sh
node --disable-warning=ExperimentalWarning --input-type=module < docs/specifications/005-agent-adoption/research/probes/issue-316/probe.txt
```

Node 26.13.0 ran this in 0.126 seconds on 2026-11-28. It creates and removes a tiny temporary directory, including its own Git repository. It never changes the working repository's product files or Git history. No dependencies are installed.

The probe copies `src/harness/build.ts`, replaces only its esbuild import with a no-op bundler, and strips TypeScript with Node. It calls the real `buildPlugin` implementation on a minimal Claude Code configuration with empty grammar placeholders. This verifies the shared helper's version writes, not a complete `pnpm run build:plugin` invocation. It then runs the unchanged `scripts/check-version-bump.ts` against fixture commits and runs both CI drift commands from the current workflow against an installer-only dirty file. The `.txt` extension keeps this throwaway code outside the repository's lint and test file sets.

The parent report records exact output and limitations: [issue-316.md](../../issue-316.md).
