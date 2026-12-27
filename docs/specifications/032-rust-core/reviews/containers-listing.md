PASS aab8bb0bfa21f2c841e4d1569c787b746532e869

Independent review of the last six commits, `971a7abc7b..aab8bb0bfa`, with release executable control `57765c695f1bde38ed78815737a69afc750da50f`. Zero new blocking findings. Read the changed source and its admission, completion, withdrawal, worker, shell and delivery callers. Earlier changes below this range are separately reviewed.

Verification on one reused Linux x64 machine with real Docker 29.7.0:

| Command or check | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | exit 0 |
| `pnpm run build`, `pnpm run lint`, `pnpm run typecheck` | each exit 0; generated bundles unchanged |
| `cargo fmt --check` | exit 0 |
| `cargo build --locked --release -j3 -p squeal-cli` | exit 0, fresh candidate target directory |
| `cargo test --locked --release -j2 -p squeal-hosts --test hosts container::shell -- --nocapture` | 6 passed |
| `cargo test --locked --release -j2 -p squeal-engine --test assembly container::beside -- --include-ignored --nocapture --test-threads=1` | 11 passed |
| Throwaway real-Docker transport integration probe | passed; source and receipts preserved with evidence |
| Exact-head [Rust parity 52034496115](https://github.com/hearsay-tools/squeal/actions/runs/52034496115) | all 14 jobs passed |
| Exact-head [Rust 52034493587](https://github.com/hearsay-tools/squeal/actions/runs/52034493587) | Linux x64 and ARM passed; known macOS clippy failure: unused `TELL`, `tests/assembly/memory.rs:5` |

These are targeted review checks, not a local full-suite claim. The Rust suite is outside the configured default Squeal test group. No scored benchmark was run; concurrent review timings do not establish the advertised speedup.

Run A: 60 seeded histories per runner, each compared with an independent plain runner inside the actual selected container. Pytest and Jest used their own fresh collection commands; node:test used an independent file glob. Per-file verdicts were checked separately, including currentness and the exact selected file list.

| Runner | Judged post-edit answers | After listing-dependent changes | Wrong answers or file lists |
| --- | ---: | ---: | ---: |
| pytest | 180 | 150 | 0 |
| Jest | 180 | 150 | 0 |
| node:test | 180 | 150 | 0 |

Histories covered source, new/deleted/renamed tests, config, conftest/setup, real wheel installation inside Docker, mounted JS installation metadata and lockfile, image/user, cwd, environment, ignored imports and Git branch changes. Edits also interrupted gated runs. Initial fixture/judge setup errors were corrected and excluded from these totals.

Run B: 30 mutations, ten per runner, all confirmed to occur while a primed Stop hook was inside a delayed Docker inspect. Installs, new tests, config, conftest/package metadata and environment changes were found by the following question; all 96 answers and file lists matched. The base repeated all 30 overlaps and matched too. Earlier runs with no overlap do not count.

Five actual open-shell kills, five container restarts, five 20-second pauses and five forced removals each recovered correctly: 60 candidate answers matched, as did 60 base control answers. No fixture container or daemon remained after the completed controls. Recovery during a pause includes the intentional 20 seconds; no hook waited for that pause to end.

The table counts measured main hook invocations whose wall time exceeded 1.800 seconds, excluding prime and follow-up calls. The coordinator clarified that the requirement is the 1.8-second internal cutoff plus the few milliseconds needed to exit, rather than a strict subprocess wall-time threshold.

| Condition | Candidate frequency; maximum | Base frequency; maximum |
| --- | --- | --- |
| 30 overlapping changes, Docker inspect delayed 450 ms | 3/30; 1.8073 s | 5/30; 1.8062 s |
| Five Docker pauses | 5/5; 1.8100 s | 4/5; 1.8082 s |
| Fifteen other faults, Docker unpaused | 3/15; 1.8126 s | 0/15; 1.6524 s |

All measured main calls returned by 1.813 seconds. This exercises the cutoff rather than demonstrating a quiet-host performance distribution.

Open-shell transport matched fresh `docker exec` byte-for-byte for non-root user, cwd, quoted environment, multiline marker-like output and 20,971,521 bytes of output. Nonzero exit, signal, timeout and cancellation produced no successful shell answer; fallback/replacement recovered. Closing the runner removed its container. The completion path reuses a listing only after the worker confirms its identity and withdrawals; a fresh publication stops that proof. Hook confirmation still checks the producer.

Pre-existing, reproduced on base and head: overwriting an ignored installed JS package without any lockfile can retain wrong current passes; the consistent-install histories above include a root lockfile.
Pre-existing, reproduced on base and head: a cancelled shell child can remain until container close; close removed it. A transient `daemon cleanup failed` stop also occurred on both controls, with no remaining owned container or daemon in the final inventory.

Not tested: output beyond 64 MiB, every third-party pytest plugin, real macOS Docker, and scored benchmark cells. Required runs A and B were completed. The machine is retained only for the next expressly requested review and will be deleted after it.

Evidence: `reviewc2-evidence.tar.gz`, published with the review task, contains probes, raw comparisons, CI snapshots and timing receipts. The final docs-only Squeal status reported no daemon and no verdict in the isolated report checkout; it does not replace the executable checks above.
