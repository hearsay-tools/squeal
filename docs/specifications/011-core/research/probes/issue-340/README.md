# Issue #340 throwaway probe

Direct-source component probe, not a fixture to ship. It uses no test runner,
browser, daemon, filesystem store or credentials. `SetupFailures` is exercised
at its restoration and outcome seams. `readVerdict` gets synthetic read rows;
`queueFullSuite` gets a minimal ledger. It cannot reproduce a daemon restart,
revision reconciliation, or the reporter's `prepr` command.

Examined commit: `6e687c08306484700caca91a30a9d249a6acd493`, package 0.1.693.
The report compares the relevant functions with release 0.1.683.

Commands run from the repository root, 2026-11-30:

```sh
pnpm exec esbuild research/probes/issue-340/probe.mjs --bundle --platform=node --format=esm --outfile=/tmp/issue-340-probe/probe.mjs
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
boat run --no-env --type small --push /tmp/issue-340-probe --timeout 60 -- node probe.mjs
```

After execution the probe was moved to
`docs/specifications/011-core/research/probes/issue-340/` and its relative imports
were adjusted. To rerun, use that directory for the esbuild input above.

The initial probe ran in `bx_qsjqpwap` (2 seconds, exit 0); the final version,
with checkpoint selection and group rendering added, ran in `bx_s4w4fvxg`
(3 seconds, exit 0). Both sandboxes were automatically deleted. Node was
v24.22.1. The final bundle was 212.0 KB; it and dependencies stay out of git.
Final output is in `output.txt`. No full suite or actual browser ran.
