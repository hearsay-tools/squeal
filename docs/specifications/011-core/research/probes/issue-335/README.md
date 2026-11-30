# Issue 335 source-seam probe

Throwaway research fixture. From the repository root with dependencies installed:

```sh
node --import tsx docs/specifications/011-core/research/probes/issue-335/probe.mjs
```

Calls the real `RunCollector` and `buildReport` with synthetic Vitest-shaped test
objects. The 25-second durations are metadata; nothing sleeps. The probe checks
the file-completion boundary and crash invalidation. It does not launch Vitest,
a browser, the daemon, the store or a CLI status command. Mid-run `buildReport`
calls inspect its filter; production calls it after execution returns.
