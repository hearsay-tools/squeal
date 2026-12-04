# Issue 359 throwaway probe

This is a throwaway synthetic CLI probe, not a product test. It uses three
dependency-free node:test files in a manual group named `browser`, with an
external readiness marker standing in for a recovered service. It installs
nothing, runs no browser, and writes no product file. Its temporary repository
has no commit. Config and runtime directories are isolated; the daemon is
stopped and the fixture removed on completion.

Run with the shipped launcher, only below the host load limit:

```sh
node docs/specifications/011-core/research/probes/issue-359/probe.mjs "$HOME/.codex/plugins/data/squeal-hearsay/bin/squeal"
```

The probe checks load before creating the fixture. The only invocation on
2026-12-04 was skipped at that guard; the fixture and CLI sequence are therefore
unvalidated. The original invocation preceded relocation into this directory:

```sh
node research/probes/issue-359/probe.mjs "$HOME/.codex/plugins/data/squeal-hearsay/bin/squeal" > /tmp/issue-359-probe-output.txt
```

Output, process exit 3:

```text
{"date":"2026-12-04T16:40:32.223Z","node":"v26.13.0","load":19.79,"cpus":16}
SKIPPED: one-minute load exceeds CPU count
```

If later run, the probe prints each exact command and its output/exit. Its
intended sequence is a manual group run that establishes two passes and a file
load failure, service recovery without a fixture edit, environment retry, mixed
named text and JSON status, manual-only status, then a narrow group run and the
final named status. None of those intended outcomes was observed in this run.
