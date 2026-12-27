# Issue 391 reproduction

- **Issue:** Rust beta: after a change to a Vitest setup file, most tests wait two minutes before they run
- **Squeal versions:** 0.2.0-beta.98 and 0.2.0-beta.99 (reported); comparison stable 0.1.812
- **Host:** Linux x64; 16 CPUs; one-minute load average 20.11 (above CPU count) at triage
- **Commands:** `nproc`; `uptime`; reported probe command `bench/runners/run.sh --beta squeal--v0.2.0-beta.99 --stable squeal--v0.1.812 --legs "vitest" --out /tmp/result`
- **Reported evidence:** beta runs left 96 of 100 Vitest files queued for about 120 s after a setup-file edit, while stable ran the files together; the issue attributes this to the `EditCatchUp` wait and setup-file input classification.
- **Verdict:** not reproduced, because the one-minute load average was above the CPU count, so live reproduction was skipped as required by triage policy.
