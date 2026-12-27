# Issue 390 reproduction

## Verdict

**Not reproduced, because** the host's one-minute load average was 17.76 while `nproc` reported 16 CPUs; the triage instruction requires skipping a live reproduction when load exceeds CPU count.

## Environment and command

- Squeal version examined: repository revision `origin/main` (current package version 0.1.812; issue reports Rust beta 0.2.0-beta.98 and beta.99).
- Host load: `uptime` at triage reported `load average: 17.76, 18.49, 14.31`; `nproc` reported `16` CPUs.
- Reproduction command from the issue (not run):

```sh
bench/runners/run.sh --beta squeal--v0.2.0-beta.99 --stable squeal--v0.1.812 --legs "jest" --out /tmp/result
```

The issue's direct command is also recorded as `squeal run --all --wait 600000`, which allegedly exits 3 with `checkpoint ended abandoned` immediately after start in Vitest and Jest projects.

## Evidence

- **Verified by command:** `uptime` and `nproc` produced the load and CPU values above.
- **Read in issue #390:** the reporter states the failure reproduced in beta.82, beta.98 and beta.99 for Vitest and Jest, while stable 0.1.812 completed; they identify `checkpoint.rs:164` as a likely key-change/abandon path when tests first read JSON files.
- **Not tested:** no benchmark or live project was started because the required load gate was exceeded.

## Open questions

A quiet-host run is needed to determine whether current `origin/main` still reproduces the beta behavior and whether the first test-file list key change is sufficient to explain the abandoned checkpoint across Vitest and Jest.
