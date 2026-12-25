# Issue 389 reproduction

- **Issue:** Rust beta: a Python environment folder as `python` is refused in a Docker container
- **Squeal versions:** 0.2.0-beta.98 and 0.2.0-beta.99 (reported); comparison stable 0.1.812
- **Host:** Linux x64; 16 CPUs; one-minute load average 25.91 (above CPU count) at triage
- **Commands:** `nproc`; `uptime`; no live Docker or Squeal reproduction was run
- **Verdict:** not reproduced, because the one-minute load average was above the CPU count, so live reproduction was skipped as required by triage policy.
