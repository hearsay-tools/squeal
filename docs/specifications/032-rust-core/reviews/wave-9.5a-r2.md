# FAIL 90614a6638959f8056d1a21d2a5ceb18bfc5cfce

Wave 9.5a R2, `cand/032w9.5a`, rows 032-291 through 032-293. **3 proven blockers, 1 should-fix, 1 note, 0 nits.** The exact [R1](wave-9.5a.md) examples now pass. B1 still permits a second slot grant, B2 can select the wrong remote and B3 still changes lane membership. B4-B7 and S2-S3 are closed against the [repair brief](../tasks/wave-9.5a-repair.md). S1 catches the two original imports but misses a nested group.

## Verification

Clean checkout, `GIT_NO_REPLACE_OBJECTS=1`. Reviewed the repair delta against R1, not a second review of unrelated foundations. Output excerpts:

```text
git rev-parse HEAD
90614a6638959f8056d1a21d2a5ceb18bfc5cfce
git diff --stat 21fc30bbda..90614a6638          46 files changed, 2031 insertions(+), 457 deletions(-)
git diff --stat 48928ebc97..90614a6638          75 files changed, 11882 insertions(+), 1 deletion(-)
pnpm install --frozen-lockfile                Done in 164ms using pnpm v12.15.0
pnpm run lint                                exit 0, 5485 files, 3 warnings, 2 infos
pnpm run typecheck                           exit 0
pnpm run build                               exit 0
git status --short                           (empty)
cd rust
~/.cargo/bin/cargo --version                 cargo 1.100.1 (3acc79c0c 2026-11-05)
~/.cargo/bin/cargo fmt --check               exit 0, both TMPDIRs
~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 12.97s (symlink: 0.07s)
~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote
test result: ok. 102 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.41s
TMPDIR="$TMPDIR/link" ~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote
test result: ok. 102 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.37s
```

- `link` pointed to the scratch root. Cargo tests ran under `squeal hold`. `squeal status --wait 60000 $(git diff --name-only 48928ebc97..90614a6638 -- rust)` at revision 7: **No verdict** for Rust paths. Worktree: known failures 0; not current: 1 of 2892 test files (1 unknown). The same wait for the review file gave no verdict at revision 8, same counts. No local full suite. No step 6c benchmark: standalone crate, no production daemon, scheduler, store, hook or delivery wiring.
- `gh run list --commit 90614a6638959f8056d1a21d2a5ceb18bfc5cfce` and `gh run view`: Private material 49512975260 passed. Rust 49512975460 passed Ubuntu x64 and ARM but failed on macOS. `gh run view 49512975460 --log-failed`: unchanged `squeal-ps/tests/model.rs:434`, `every_case_is_typescripts`, first socket `squeal-$ID(alpha).sock` vs expected `squeal-0123456789abcdef.sock`. Attribution to this candidate is unverified. Rust parity 49512975408 pending. No TypeScript CI run listed. These do not drive the verdict.
- Full candidate: only docs and Rust. `rust/Cargo.lock` adds just the local `squeal-remote` package. No repair edits to manifests, lockfile, board, `src/` or plugins. Workspace `unsafe_code = "deny"`, no `unsafe` in the crate. `cargo metadata --locked --format-version 1 --no-deps` lists one integration target, `tests/remote.rs`. Longest crate file: `src/settings/load.rs`, 299 lines.
- Independent scratch probes: `pnpm exec tsx` imported the checkout's TypeScript on Node 26.13.0 and 22.19.0. `rustc --edition 2024` linked the candidate Cargo artifacts. Same fixture bytes, fresh scratch HOME/XDG directories, fake SSH and provider callbacks. No live machines or user stores. Paths below are relative to `rust/crates/squeal-remote/` or `src/core/runner-host/remote/`.

## Blockers

### R2-B1 · proven · 032-293: opaque v1 slots still bypass the cap

`src/registry/record.rs:26,52-56`, `src/registry/store.rs:32-49,74-80,199-205`, `src/lease/slot.rs:109-145`. Both `machines-store.ts:250-266` and Rust `v1` accept any string status and an array of SSH arguments. Rust's stricter typed projection hides the entire slot from the locked edit when the status is unknown or one argument isn't a string. Re-inserting it after the decision is too late. TS `slot-lease.ts` uses the slot's provider, pool and lease, not its transport or status, to count it.

Seed with TS `claimSlot` at 10: pool `p`, cap 1, repo `repo`, A at `/a`, scope `here`. Reset before each mutation. Claim B at `/b` at 11 in the same scope, liveness always `alive`.

| Single change | TS read / held / claim | Rust visible / held / claim | Raw Rust file after claim |
| --- | --- | --- | --- |
| `status:"future"` | 1 / 1 / full | 0 / 0 / Held | `slot:p:0` twice, A and B |
| `status:"\ud800"` | 1 / 1 / full | 0 / 0 / Held | same |
| `sshArgs:[1]` | 1 / 1 / full | 0 / 0 / Held | same |

These are accepted reader inputs, not a claim that today's typed writer produces them. The lease is valid and unchanged in each. R1 required accepted occupants to participate in the locked decision. Preserve the raw v1 fields and project slot identity and lease independently of machine-only typing. Exercise the cap and lowest-free-index cases and assert the **raw** records, not just `db.read().machines`.

### R2-B2 · proven · 032-291: symlink lookup regressed for a JS-only path

`src/settings/load.rs:215-235,243-252` vs `settings.ts:554-560`. Make sibling directories `a` and `b`, and a symlink `a/foo� -> ../b` (literal U+FFFD). Configure the absolute key ending in `a/foo\ud800` for `box`. Set a second key `fallback` for `old`, and put `[remote]\nurl = fallback\n` in the supplied common directory's `config`. Look up **b**.

| Configuration | TypeScript | Rust |
| --- | --- | --- |
| Legacy lanes, `remoteLaneFor` and `stackFor` | box / box | old / old |
| Named stacks, `stackFor` | box | old |
| Literal `a/foo�` key, both forms | box | box |

Node's `realpathSync` follows the link and returns `b`. Rust skips the filesystem entirely when `path.as_str()` is `None`. Before the repair the lossy path did reach `canonicalize` in this case. Do not restore unconditional lossy equality: a missing key or an ordinary directory must not alias U+FFFD. Resolve dot segments first, encode only for filesystem probes, and preserve JS units in components not replaced by link resolution. Test all three filesystem states with URL fallback, both entry shapes and both overwrite orders.

### R2-B3 · proven · 032-291: IDNA mapping changes valid and invalid lanes

`src/settings/providers/url.rs:60-76`, `src/settings/providers/url/domain.rs:10-35`, `tests/remote/settings/domain-table.mjs:31-36`. Compared TS `laneOf` to Rust `parse_settings` on 216 host inputs, including mixed-direction labels, mapped characters, IPv4 and international names. These three differed on **both** Node versions for **all four** fields: Agent37 `apiBaseUrl`, Proxmox `apiUrl`, and each provider's `proxy`. For Proxmox use `pveNode:"pve", template:100, pool:"test"` and `apiUrl:"https://pve"` when testing proxy.

| URL | TS | Rust |
| --- | --- | --- |
| `https://xn--ａ.com` (U+FF41) | rejects | keeps |
| `https://xn--a.é` | rejects | keeps |
| `https://xn--bcher-kｖa.de` (U+FF56) | keeps | rejects |

The generator maps ASCII results only for `[.0-9a-fx]`. `ａ` maps but `ｖ` does not. `valid_label` accepts every ASCII label and rejects any remaining non-ASCII `xn--` label. That misses validation of encoded labels on the international domain path. Fix mapping and encoded-label validation together in the shared host parser, not by banning `xn--`. Keep `xn--bcher-kva.de` as a positive control. Add all four consumers to the regression matrix without new dependencies.

Node 26: 3/216 inputs differed. Node 22: 33/216 differed, including differences between Node versions themselves (`xn--a.com` accepted on 26, rejected on 22). Only common failures drive this blocker. The existing live-Node URL test passed even when run alone on 22.19 (`cargo test --locked -j 2 -p squeal-remote --test remote settings::urls::provider_api_and_proxy_hosts_match_live_node -- --exact`, 1 passed).

## Should-fix

**R2-S1 · proven.** `tests/remote/settings/boundaries.rs:83-97`. Running the candidate's `violations` for `settings/providers/agent37.rs` now catches `use super::proxmox as other;` and `use crate::settings::providers::{proxmox as p, provider_of};` and permits a shared name aliased to `proxmox`. But `use super::{url::{secure, proxy}, proxmox as p};` returned `[]`. The first `}` ends the scan early. Track group depth and add this compiling negative control. No sibling import found in the candidate.

## Note and nits

**N1 · proven synthetic input, producer reach unverified.** `src/registry/record.rs:82,144-146`, `src/settings/mod.rs:89-92`. A no-op rewrite of `slotIndex:1e20` with matching id `slot:p:100000000000000000000` kept `100000000000000000000` in TS but wrote `-1` in Rust (`usize` saturation then signed cast). Preserve untouched numeric values outside the index representation. This is not a realistic lowest-free index and the cast predates the repair. No nits.

## What fits

- **B1 named cases.** The same locked matrix returned one row, one held, `full`, byte-equal files for `leaseSeenAt:10.0` and `10.5`, `createdAt:1e1`, `lastUsedAt:1e1`, `v:1.0`, `slotIndex:0.0` and lone surrogates in template, worktree id and root. `verifiedMachine` and `verified_machine` both read `10.0`, `10.5`, `1e1` as 10, 10.5, 10. A no-op `changeMachinesSoon` vs `Registry::change` matched all 914 bytes including `places.tree`, lone surrogates, nested lease extensions and fractional timestamps. Locked shared claims selected `newer` (10.2 over 10.1), not the U+FFFD template or a live lease. All 2,056 output bytes matched.
- **B2/B3 named cases.** `a/j -> ../b/x`, key `a/j/..` matched `a`, not `b`. Both overwrite orders, missing surrogate paths, distinct raw URL keys and URL fallback agreed for lanes and stacks. Both implementations rejected `pve／.example` and `pve.0x10000000000000000` and kept `bücher.de`, `例え。テスト`, `مثال.إختبار` and `faß.de` under HTTPS.
- **B4 closed.** `LoadedPolicy` through `command_needs` and fake SSH for `{"*":["git"],"\ud800":["node"]}` gave `tests need git; not found on PATH there`. Reload with only node missing retained the exact glob and route text. Names `\ud800` and U+FFFD and version arguments `\udfff` and U+FFFD remained distinct, matching TS.
- **B5 closed.** Fake SSH returned `[]` for discovery, then `🙂` plus 3,999 `a`s on stderr. Local `localstub --version` printed U+FFFD plus that suffix. Both refused. The entire JSON-quoted refusal matched (8,070 UTF-16 units), including escaped `\ude42` there versus U+FFFD here.
- **B6 closed.** Missing default and override both named `spawn ssh` or `spawn <scratch>/not-ssh` at `ssh_failure`. TS `ENOENT` vs Rust `No such file or directory (os error 2)` preserves the operation, path, cause and remedy. This is human diagnostic wording, not a different result (D15).
- **B7 closed.** Non-root, state directory 0500: both returned `gone:1, slots:1, aborted:false`, one failed target `not claimed: EACCES`, no released slot and unchanged bytes. `prune.ts:121-125,158-177` counts expired slots **found**, not committed removals. Only committed removals produce Rust release outcomes. In the gated case both stopped waiting before the gate opened, with zero outcomes and one release started. The first claim stayed `deleting`, the second untouched. Late success did not forget it. Next prune emptied both registries.
- **S2 closed as requested.** Epoch-mtime `<live pid> old` was taken by TS `tryLocked` but not Rust. `locked` timed out naming the lock, unverifiable PID and recovery. This deliberate live-holder fence is in the brief, not an assertion of identical stale-lock behavior. No actual PID reuse or macOS lock probe claimed.
- **S3 closed as requested.** `src/lease/evicted.rs:19,44,90-144`: four workers maximum, fallible spawn, deadline checks before dispatch and release, one remaining wait budget. With 64 gated callbacks and 100 ms TS started all 64 and logged 64 unfinished at 100 ms. The Rust test requires 1-4 starts, all 64 logged and still present, zero starts at zero budget. The fan-out difference is required. Mixed success left only the failed claim. OS thread-creation failure was inspected, not injected.

## Inputs for the next slice

Repair and re-review R2-B1 through R2-B3 first. Keep the tests in `tests/remote.rs` submodules. Retain the [R1 integration order and budgets](wave-9.5a.md#inputs-for-the-next-slices): resolve settings and policy before routing, re-read the cap under the slot lock, claim before acquisition, record before heartbeat, verify before recording machine facts. Carry `JsString` through policy, facts and persisted identities. Prune callbacks may outlive abort: pass the provider its own cancellation signal and let only the caller forget a successful claim. Keep the 20 s exit budget shared. No end-to-end remote execution or release claim.
