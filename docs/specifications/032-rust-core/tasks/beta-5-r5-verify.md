# Beta.5 follow-up: R5 verification

Use the exact dispatch SHA. Set `GIT_NO_REPLACE_OBJECTS=1`. Keep all runs
isolated and heavy work on disposable Boat. Commit locally only. No live
install changes, credentials in logs, pushes or edits outside your report.
Report any correctness failure immediately.

## Independent review

Use /reviewer. Check the delta from `6f326fb8652b` against 032 D15, 011
C6/C15, 019 D6, `reviews/beta-5-fixes-r4.md`, `reviews/beta-5-r5-early.md`
and `research/beta-5-validation.md`. Test the reasoning about all retry
paths, the last read, moving keys, manual work, watchdog expiry, receipts
and delayed delivery. Separate reproduced facts from unconfirmed causes.
Assess the new tests under load. Report proven blockers as they arise.
Commit only `reviews/beta-5-fixes-r5.md` with verdict and limitations.
Coordinator owns CI and measurements. Pending runs are not passes.

## Paired benchmark

Use /worker. Follow `beta-5-r3-benchmark.md` with R5. Keep `@hooks`, 24
steps, three repetitions, default, TS `5ccbbc7cc169` against dispatch SHA.
Preserve incomplete evidence and the trend. If TS stress aborts before Rust
stress starts, also run one default `ref,stress` pair (24 steps, repeat 1)
so Rust stress goes first. Record each separately. Never compare across
machines. No additional runs or changes to gates.

## Remote checks (two independent workers)

Use /worker. Follow `beta-5-remote.md` for the assigned providers on the
matching R5 Linux x64 bundle. Repeat R4's cases; verify cleanup and digest.
Write only `research/beta-5-r5-remote-ssh.md` for OpenSSH and command,
or `research/beta-5-r5-remote-managed.md` for Proxmox and Agent37. Keep
R4 reports unchanged. Omit guest identifiers, addresses and account data.
