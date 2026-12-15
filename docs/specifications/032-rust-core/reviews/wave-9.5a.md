# FAIL 21fc30bbda24968e9cee1f5851e228d075cae3ca

Wave 9.5a, `cand/032w9.5a`, `48928ebc97..21fc30bbda`, rows 032-291 through 032-293. **7 proven blockers, 3 should-fix, 0 nits.** The most consequential failures are a second grant of a live slot and selecting the wrong repository's remote. Neither requires concurrent writers.

## Verification

Clean candidate, `GIT_NO_REPLACE_OBJECTS=1`. Output excerpts:

```text
git rev-parse HEAD
21fc30bbda24968e9cee1f5851e228d075cae3ca
git diff --stat 48928ebc97..21fc30bbda
65 files changed, 10308 insertions(+), 1 deletion(-)
pnpm install --frozen-lockfile                exit 0
pnpm run lint                               exit 0, 5484 files, 3 warnings, 2 infos
pnpm run typecheck                          exit 0
pnpm run build                              exit 0
git status --short                          (empty)
cd rust
~/.cargo/bin/cargo --version                cargo 1.100.1 (3acc79c0c 2026-11-05)
~/.cargo/bin/cargo fmt --check              exit 0
~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 13.38s
~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote
test result: ok. 83 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.19s
TMPDIR="$TMPDIR/link" ~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote
test result: ok. 83 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.17s
```

- `link` was a symlink to the scratch root. `squeal status --wait 60000 $(git diff --name-only 48928ebc97..21fc30bbda -- rust)` at revision 7: **No verdict** for those paths. Worktree: known failures 0, 1 of 2892 not current (unknown). After writing this review, the same wait for the Markdown file gave no verdict at revision 9 (0 known failures, 28 of 2892 not current). No local full suite. No benchmark: a standalone crate, not wired into the production daemon, stores, scheduler, hooks or delivery.
- `gh run list --commit 21fc30bbda24968e9cee1f5851e228d075cae3ca` and `gh run view 49505923784 --log-failed`: Private material 49505923730 passed. Rust 49505923784 failed in unchanged tests: ARM `squeal-ps/tests/model.rs:434` (first socket path differs) and macOS `squeal-daemon/tests/invocation/private.rs:138` (`""` vs `"private"`). Attribution to this diff **unverified**. Rust parity 49505923726 in progress at review, no TypeScript CI listed. Neither the pending run nor the unrelated test locations drive this verdict.
- Independent probes: `pnpm exec tsx` against this checkout's TypeScript on Node v26.13.0 and `rustc --edition 2024` linking the candidate Cargo artifacts. Scratch HOME/XDG paths for settings and registry, executable stubs for SSH, no live provider calls. Reproduction inputs and outputs below. Rust paths relative to `rust/crates/squeal-remote/`, TypeScript to `src/core/runner-host/remote/` unless qualified.

## Blockers

### B1 · proven · 032-293: v1 decoding loses live owners and stored fields

`src/registry/store.rs:67-78,196-203`, `src/registry/record.rs:9-39,68-83,142`, `src/lease/slot.rs:105-142`. `machines-store.ts` tests JS numbers and strings. Rust checks the integer variant, treats an unreadable lease as absent, and hides some otherwise valid rows in `opaque`. Reinserting them **after** the edit does not reserve their slots.

Seed with TS `claimSlot` for pool `p`, cap 1, repo `repo`, worktree `A` at `/a`, scope `here`, time 10. Reset to that file before each single edit below. At 11 claim as `B` at `/b`, same scope, liveness always alive. TS `readMachines` and `slotsOf` each returned one row and `claimSlot` returned `full` in every case.

| Single change | Rust result |
| --- | --- |
| None, or add `lease.extra:"foo"` | `Full`, one row |
| `leaseSeenAt:10.0` or `10.5` | One machine, zero held. A removed, B granted |
| `createdAt:1e1` or `template:"\ud800"` | Zero visible machines. B granted, two `slot:p:0` rows persisted |
| `v:1.0` | `is not a remote machines file`. Edit overwrote registry with B only |

A no-op `Registry::change` also deleted `places.tree:"\ud800"`, unlike TS `changeMachinesSoon`. Both retained `ext:{text:"\udfff"}`. `src/registry/verified.rs:77` similarly rejects `at:10.0` where `machine-record.ts` accepts a number, losing the verified pool on read.

**Fix:** use JS numeric value, not lexical variant, for version and times. Keep exact integer cases and compare fractional times without truncating. Keep v1 identities and nested values losslessly, including UTF-16. Ensure accepted occupants participate in the locked decision, not just serialization. Add the above claim matrix and compare no-op rewrite bytes with Node, including extensions and verified records.

### B2 · proven · 032-291: a path grants another checkout the lane

`src/settings/load.rs:171-188,214-240`, `src/pools.rs:213`. Make existing sibling directories `a` and `b/x`, with `a/j -> ../b/x`. Configure the absolute `a/j/..` as the sole repository with `target:"box"`, no Git URLs. For roots `[a,b]`, TS `remoteLaneFor` gives `[true,false]` for a match, Rust `[false,true]`. Node `realpathSync` in `settings.ts:554` resolves the dot segments first. Rust follows the link first and only normalizes lexically on failure. Also, for a nonexistent `/tmp/foo\ud800` key and literal `/tmp/foo�` lookup, TS returned `null`, Rust `box`. Lossy conversion collapses distinct names before lookup.

**Fix:** resolve lexical segments before filesystem canonicalization as Node does. Keep exact JS keys for both lanes and stacks, including raw URL keys. Test both neighboring roots and distinct surrogate/replacement keys, including overwrite order and URL fallback.

### B3 · proven · 032-291: invalid provider URL admits a lane

`src/settings/providers/url.rs:55-108`, `agent37.rs:90-92`. For `{provider:"agent37",providerConfig:{apiBaseUrl:url}}`, TS `laneOf` rejects both `https://pve／.example` (U+FF0F) and `https://pve.0x10000000000000000` with `"apiBaseUrl" must be an http: or https: URL with no credential`. Rust `parse_settings` kept both with `problems: []`. Both reject `https://bad.123` and accept `https://foo.com`. The host check misses mapped forbidden characters and treats an overflowing hex number as a normal domain label. This changes membership, not wording.

**Fix:** match the reference URL host validation in the shared validator, separating numeric syntax from overflow. Add live-reference vectors for the API and proxy callers, including accepted international names. Keep the slice's dependency constraint.

### B4 · proven · 032-292: valid policy cannot be normalized

`src/commands_there.rs:19-49`. Load `{"requires":{"commands":{"*":["git"],"\ud800":["node"]}}}` via `squeal_policy::LoadedPolicy::of`. Problems: `[]`. The validated leaf still holds both keys. `command_needs` returns `None` because `glob.as_str()?` fails. TS `daemon/required-commands.ts` keeps global `git` and the file-specific `node`. A single glob makes even the unrelated global check unavailable to this API. No claim about how a future caller handles `None`.

**Fix:** carry `JsString` through normalized globs and routes, and audit the validated command and version fields at the same conversion. Add a policy-to-probe test that still refuses missing global `git` and preserves the exact glob on reload.

### B5 · proven · 032-292: SSH tail changes a command refusal into acceptance

`src/ssh/run.rs:103-117`, `src/ssh/look.rs:84-90,111-128`, `src/commands_there.rs:72-80,136-166`. Require global `localstub --version`. Have fake SSH return `[]` for discovery, then print `🙂` plus 3999 ASCII `a`s to stderr only. Local stub prints `�` (U+FFFD) plus the same suffix. Both exit 0. `ssh.ts` keeps the last 4000 UTF-16 units, starting `de42`. Rust `from_utf16_lossy` starts `fffd`. TS `commandsThere` refused with `tests need the same version of localstub "\ude42aaa...`; Rust `commands_there` returned `Ok` with two equal 4002-byte lines.

**Fix:** retain the exact tail as JS units through trimming, first-line selection, version facts, comparison and quoting. Add the split-pair comparison, not just a length check, to the fake-SSH tests.

### B6 · proven · 032-292: startup diagnostic loses the executable path

`src/ssh/run.rs:71-77`. Set `target.ssh` to a nonexistent scratch `not-ssh`. TS reports `could not start ssh: spawn <dir>/not-ssh ENOENT`. Rust reports `could not start ssh: No such file or directory (os error 2)`. `ssh_failure` prioritizes this message. The operator cannot tell which configured program is missing. D15 explicitly protects paths.

**Fix:** include the selected executable and operation in spawn failures, retaining the cause. Check default and override diagnostics at `ssh_failure`, not only `code: None`.

### B7 · proven · 032-293: prune loses outcomes and cannot stop waiting for release

`src/registry/sweep.rs:111-138,175-185`. Two differences from `prune.ts:160-186,275-305,340`:

- In a readable, non-writable scratch state directory (mode 0500 as non-root), put one expired slot and one non-shareable command machine with missing root. TS returned `gone:1, slots:1, aborted:false` with a failed target (`not claimed: EACCES`). Rust returned only `Err(PermissionDenied)` from the opening edit. A transient failure there also skips trying later targets entirely.
- The release callback runs inline. In a writable case set cancellation in the callback, then hold it 220 ms. Rust returned `aborted:true` only after 220 ms. A callback held until prune returns cannot complete. TS `until` stops waiting even for a non-cooperating release. The hanging-provider case is explicit in `test/runner-host/remote/prune-claim.test.ts:161-185`. The Rust test `tests/remote/registry/prune.rs:188-211` sets the flag and immediately returns from the callback, so it only proves preservation of `deleting`.

**Fix:** continue to individual claims after a non-abort preliminary edit failure. Report only committed slot removals. Give release a cancellable completion boundary so abort ends the wait, no further target starts, and late completion cannot forget the claim. Test a gated release with the gate opened only after observing the abort result, then let the next prune finish the claim.

## Should-fix

- **S1 · proven · guard blind spot.** `tests/remote/settings/boundaries.rs:25-92` scans the real tree and catches `use super::proxmox;` inside `settings/providers/agent37.rs`. Running its `violations` function on `use super::proxmox as other;` and `use crate::settings::providers::{proxmox as p, provider_of};` returned `[]` for both. Whitespace removal joins `as` to the name. Preserve token boundaries and add aliased and grouped negative controls. No actual sibling import found in the candidate.
- **S2 · plausible · legacy PID reuse.** `src/registry/lock.rs:77-109`. A legacy `<current pid> old\n` with epoch mtime gave TS `tryLocked: true`, Rust `try_lock: None`. This protects a live holder, as required, but a reused PID with no verifiable start can strand a dead lock. Actual legacy PID reuse and macOS behavior **unverified**. Keep the live-holder fence. Distinguish unverifiable ownership in timeout diagnostics and document recovery. Do not steal solely on age.
- **S3 · plausible · eviction burst.** `src/lease/evicted.rs:30-49,55-85` starts one OS thread per victim and checks the exit deadline only after spawning. A large cap reduction could exhaust thread capacity or exceed the shared deadline. Bound fan-out, handle spawn failure and test a large queue with a short deadline and a blocked release. Leave unfinished claims for prune.

## Nits

None.

## What fits

- Only docs and Rust changed. No `src/` or plugin edits. `rust/Cargo.lock` adds only the local `squeal-remote` stanza. One integration root `tests/remote.rs`, `unsafe_code = "deny"`, no unsafe code found, longest crate file 295 lines. Modules separate settings, transport, registry edits and provider effects. No hidden product environment reads or live user store writes found. The frozen 0.1.670 Node reader/writer ran locally with native TS support and round-tripped the ordinary pooled and slot fixture byte-for-byte.
- Primary/fallback settings, deferred stack resolution, problem ordering for bad siblings, provider traits, `keep:1`, `keepHours:8` with legacy alias and explicit precedence, idle 5/0 minutes by capability and per-stack defaults agree on the exercised cases. `on_machine` takes the observed Node/platform/arch and keeps local dependencies and allowed variables. The check-key vector `3407d41e…` differs from the local `2061467d…`. Coverage exclusion, environment checks, completed-file provenance and dormant/summary round trips through `squeal-sections::remote` have targeted coverage.
- SSH quoting and `-T -o BatchMode=yes`, user flags, destination, command match actual `ssh.ts`. No forced keepalives, connect timeout or `--` there. Actual `disk-check.ts` measures 20 synced 4096-byte writes, not `df -Pk`. I used D15 and the reference over those conflicting brief examples. The socket hashes machine, NUL, root. Explicit temp rather than fixed `/tmp` follows the brief: try the supplied spelling then canonical, allow 18 bytes within 104 for suffix and NUL, otherwise decline multiplexing. Tests exercise aliases, long paths, process-group isolation and a surviving master. Teardown targets only the leader, TERM then KILL with 50/250 ms waits and deferred reap.
- Ordinary multi-process writes, last-slot and machine contention, dead-owner takeover, Linux start mismatch, late heartbeat with a real daemon lock, scope checks, renewal during prune and replacement before forget have passing focused cases. The read, decision and rename share a lock. Provider release is outside it. These cases do not cover B1 or B7.

## Inputs for the next slices

1. Fix and re-review B1-B7 first. Keep regressions in the consolidated binary. Bind `load_remote_settings` and `stack_for` to the worktree and policy veto. Use `provider_of` traits, not vendor branches. Use `verified_reader` for eligible dormant stacks and `record_verified_machine` only after verification, not on intent to connect.
2. The router must call `claim_slot` with `max_leases_of` re-read inside the edit. Claim before reuse, pass the claim and slot index to acquisition, record under the lock, then start the share heartbeat. Use 60 s heartbeats, 600 s TTL, 10 s lock wait. A live local daemon outranks elapsed TTL. Drop the old hold before another starts. Release carried slots with the machine. Only forget exact successful deletion claims. Exit eviction has 20 s total.
3. Connect with explicit `WorktreeEnv`, `control_socket` then `multiplexed` when available. Budget `close_master` at 10 s, local probes at 30 s and `probe_disk` at 60 s. Apply Git major/minor floor, command facts against current policy, environment and machine checks before using results. Recheck refusals after 5 minutes or on wake. Offer replacement only on the held, eligible sleep-on-idle machine, twice per rolling hour per share. On exit call `remove_at_exit` through `claim_removal`; only `NotPending` permits ordinary release.
4. Tree sync, bundle/install, live providers, pool router, lane and CLI integration are still later work. No live network, billing, end-to-end remote execution or release claim here.
