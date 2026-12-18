# Wave 10d-A R2 Addendum: PASS under Human Decision (`askSeq: 1358`)

**Verdict: PASS** on `7690deb3b0d706df742cfbcdbe5532933f76556d` (the unchanged executable code reviewed in `reviews/wave-10d-a.md` and `reviews/wave-10d-a-r2.md`), per human decision (`askSeq: 1358`, 2026-12-18). The original R2 FAIL (`reviews/wave-10d-a-r2.md`) remains on record.

## Single-Owner Deadline Rule

- `invocation::stdio` + `Watchdog` is the single owner of the 2 s hook deadline (`src/invocation/mod.rs:115-135`, `src/invocation/watchdog.rs`).
- R2 independently proved that both original watchdog cuts (`N=1` delayed `joined`, `N=2` delayed `silent`) and holding watchdog exit (`exit:delay_enter`) all **FAIL** the startup fixture across both Node orders (`26.13.0/22.19.0` and `22.19.0/26.13.0`). No watchdog exit can be masked.
- The sole remaining R2 finding (`N=3`, injecting a 2.3 s kernel delay on the test-only `complete` datagram write *after* `invocation::stdio` had already completed in ~80 ms and joined the watchdog) is accepted: once `stdio` returns and joins the watchdog, the hook's work is finished. The post-disarm `complete` datagram attests timely `stdio` completion and watchdog join, not its own post-hook test-socket syscall latency (requiring a follow-up receipt datagram would regress without bound).

## Folded Follow-up

- Per `askSeq: 1358`, the pre-existing `BUSY` (`SQLITE_BUSY` extended code `5`) flake observed at `tests/hook_process/endings.rs:143` (`private_waiter_trims_a_rekey_then_reselects_for_timeout_seen`) on `cand/032w10d-a-r2` `Rust parity` (`50257163842`, `dev-first`) is folded into Wave 10d-B as a test-only polling helper fix (bounded busy-timeout read in `endings.rs`, keeping the production `261`-only recovery policy in `writer/database.rs` unchanged).
