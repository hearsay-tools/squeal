# Throwaway issue #366 probe

A dependency-free node:test reproduction of a stale current FAIL after Git stages and commits generated output. It creates its own `/tmp` repository, runs the installed Squeal CLI, stops its daemon, then removes that repository. It changes no product source, real repository index, HOME configuration or dependency installation.

Run from the repository root, only below the host's CPU count in load:

```sh
SQUEAL_CLI="$HOME/.codex/plugins/data/squeal-hearsay/bin/squeal" \
  node docs/specifications/011-core/research/probes/issue-366/probe.mjs
```

The script records load, CPU count, Node and Squeal versions, every CLI command, stdout/stderr and exit status. `output.txt` records the successful 0.1.776 reproduction. Home and temporary paths and the inherited session ID are redacted. This is a throwaway behavioral probe, not a product test or performance benchmark. See the parent findings file for the runner difference from the original Vitest report and the initial corrected setup.
