# FAIL 5802963739cd944e7c4c0d33a0ebb43645485e7b

Wave 9.5a R3, `cand/032w9.5a`. **1 proven blocker, 0 should-fix, 1 board note, 0 nits.** All named examples in [R2](wave-9.5a-r2.md) pass. The R2-B3 replacement regresses a class of `xn--` labels both reference runtimes accept. A configured root can now select a different remote. R2-B1, N1, B2 and S1 are closed.

## Verification

Clean checkout, `GIT_NO_REPLACE_OBJECTS=1`. Scope: [approved repair](../tasks/wave-9.5a-repair-r2.md) and its delta only. Output excerpts:

```text
git rev-parse HEAD
5802963739cd944e7c4c0d33a0ebb43645485e7b
git diff --stat 90614a6638..HEAD                 23 files changed, 750 insertions(+), 759 deletions(-)
git diff --check 90614a6638..HEAD                (empty)
pnpm install --frozen-lockfile                   Done in 160ms using pnpm v12.15.0
pnpm run lint                                   Checked 5484 files in 2s. No fixes applied. 3 warnings, 2 infos
pnpm run typecheck                              exit 0
pnpm run build                                  exit 0
git status --short                              (empty)
cd rust
~/.cargo/bin/cargo --version                     cargo 1.100.1 (3acc79c0c 2026-11-05)
~/.cargo/bin/cargo fmt --check                   exit 0, normal and symlink TMPDIR
~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 13.59s (symlink: 0.08s)
~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote
TMPDIR     Node         passed  failed  ignored  filtered out  time
normal     26.13.0         108       0        0             0  1.38s
normal     22.19.0         108       0        0             0  1.19s
symlink    26.13.0         108       0        0             0  1.45s
symlink    22.19.0         108       0        0             0  1.20s
```

- Cargo tests ran under `squeal hold`. `squeal status --wait 60000 $(git diff --name-only 90614a6638..HEAD -- rust)` after initial startup timeout: revision 0, `No verdict` for all 21 Rust paths. Worktree: known failures 0; not current: 1 of 2892 test files (1 unknown, `test/checkout/left-under.test.ts`). Same wait for the review file at revision 1: no verdict, same counts. No local full suite. No process 6c benchmark: no production store, daemon, scheduler, hook or delivery wiring.
- `gh run list --commit 5802963739cd944e7c4c0d33a0ebb43645485e7b` and `gh run view 49521706558`: Private material 49521706525 passed. Rust 49521706558 passed Ubuntu x64 and ARM, macOS 26 pending. Rust parity 49521706549 pending. No TypeScript CI run listed.
- Scratch probes: `pnpm exec tsx` on Node 26.13.0 and 22.19.0 imported this checkout's TypeScript. `rustc --edition 2024` linked the candidate's Cargo artifacts. Same fixture bytes, disposable HOME/XDG directories, injected liveness, no provider calls or live stores. Rust paths below are relative to `rust/crates/squeal-remote/`.

## Blocker

### R3-B3 · proven · 032-291: encoded-label validation drops a configured remote

`src/settings/providers/url.rs:4-10`, `src/settings/load.rs:190-197,222-228`. For `https://xn--a-.com` and `https://xn--abc-.com`, `Url::parse` returns `IdnaError`. The locked `idna` 1.1.0 rejects a final delimiter with no following Punycode digits. Both Node builds accept these ASCII hosts. Compiling `90614a6638`'s isolated `url.rs` and its modules with the same `plain` predicate gave `true true true` for `api_base`, `secure`, `proxy` on both hosts. This is a regression in the R2-B3 validator, not a Node-version split.

Reproduce with a real directory as `<root>`, `[remote]\nurl = fallback\n` in the supplied common directory's `config`, and this `pools.json`:

```json
{"repositories":{
  "<root>":{"provider":"agent37","providerConfig":{"apiBaseUrl":"https://xn--a-.com"}},
  "b":{"provider":"agent37","providerConfig":{"proxy":"https://xn--a-.com"}},
  "c":{"provider":"proxmox","providerConfig":{"apiUrl":"https://xn--a-.com","pveNode":"pve","template":100,"pool":"test"}},
  "d":{"provider":"proxmox","providerConfig":{"apiUrl":"https://pve","pveNode":"pve","template":100,"pool":"test","proxy":"https://xn--a-.com"}},
  "fallback":{"target":"old"}
}}
```

| Input in all four fields | TS `loadRemoteSettings` + `remoteLaneFor` (both) | Rust `parse_settings` + `remote_lane_for` |
| --- | --- | --- |
| `https://xn--a-.com` or `https://xn--abc-.com` | 5 lanes, 0 problems, root | 1 lane, 4 problems, `fallback` |
| `https://xn--bcher-kva.de` | 5, 0, root | 5, 0, root |
| `https://xn--ａ.com` | 1, 4, `fallback` | 1, 4, `fallback` |

D15 and 032-291 require the same routing decision. No DNS assumption is needed: the selection changes before acquisition. Add these controls to `tests/remote/settings/urls.rs:181` and assert the selected route. Keep one shared validator. Limit any compatibility handling to the demonstrated host class, still validating credentials, ports, schemes, other labels and suffixes through `url`. Do not accept every `IdnaError` or restore the tables. If strict `url` rejection is preferred, that changes the contract and needs a human decision under process step 6.

## What fits

- **R2-B1 and N1.** `src/registry/record.rs:20-79` now has the same required shape as `machines-store.ts:250-266`. Arbitrary string statuses and JSON array items survive. `src/registry/store.rs:53` has no opaque side list. `src/lease/slot.rs:142-156` narrows only in-range integers for free-index search. Seed A at `/a`, pool `p`, scope `here`, time 10. Reset per edit, always alive. Mutations: `status:"future"`, `status:"\ud800"`, `sshArgs:[1]`, nested mixed arguments with `\udfff`, and literal `slotIndex:1e20` with matching id. Per Node build, 25/25 operations matched read and held counts before and after, results and all 20,113 raw bytes. No-op, B at `/b` claiming at 11 with caps 1 and 2, A renewal and A release all matched. Cap 1 returned `full:1:1`; cap 2 gave B index 1 except index 0 beside the large index. The large value rewrote as `100000000000000000000`, not `-1`.
- **R2-B2.** `src/settings/load/roots.rs:8-66` resolves dots before probing, keeps non-link UTF-16 components and falls back to the lexical key on failure. Per build, 32/32 configurations matched the selected key, stack target and legacy lane. Tested missing and ordinary `a/foo�`, `a/foo� -> ../b` with the `a/unused/../foo\ud800` key, and `a/j/..` with `j -> ../b/x`. Both lane and named stack forms, both orders with URL fallback and both orders with the literal root. The lone key took fallback for missing and ordinary paths, `box` for `b` through the link, and `box` for `a` after dot resolution.
- **R2-B3 vectors.** All 239 checked-in URLs × 4 fields matched live TS `laneOf` on each build. Both sides rejected `xn--ａ.com`, `xn--a.é`, `pve／.example` and `pve.0x10000000000000000` under HTTPS. Both kept `xn--bcher-kｖa.de`, `xn--bcher-kva.de`, `bücher.de`, `例え。テスト`, `مثال.إختبار` and `faß.de`. Of 45 additional URLs, `xn--abc-` and `xn--a-.com` disagreed with both builds. Differences with just one build do not drive the verdict. The split for `xn--a.com` and `aא.é` is explicit at `tests/remote/settings/urls.rs:203`.
- **Dependency and scope.** `cargo tree --locked -p url` and `--target x86_64-unknown-linux-musl --offline`: no native build dependency in the URL tree. Only `url`, `form_urlencoded`, `idna` and `idna_adapter` added to the lock. The adapter reuses `icu_normalizer` and `icu_properties` 2.4.0. No OpenSSL or native-tls. The workspace already has `cc`, SQLite and jemalloc bindings. No musl build claimed. `Cargo.toml:10` justifies `url`; all four former IDNA modules and the table generator are gone. One integration target (`cargo metadata --locked --format-version 1 --no-deps`), largest file 296 lines, workspace `unsafe_code = "deny"`, no unsafe code or TS, plugin or board edits.
- **R2-S1.** `tests/remote/settings/boundaries.rs:24-47,204-232` tracks group depth. The compiled and stringified `use super::{url::{secure, proxy}, proxmox as p};` reports exactly one sibling violation. Alias controls and the source scan passed.

## Should-fix, notes and nits

No should-fix or nits. **Board note · proven.** `docs/board/active/032-rust-core.md:17` still says zero new third-party crates. The approved repair (`askSeq: 1462`) supersedes that condition. Coordinator: record the exception when folding the review.

## Inputs for the next slice

Resolve R3-B3 and re-review the new SHA before integration. Keep `JsString` and raw argument values until transport validation. Retain the [R2 integration order and budgets](wave-9.5a-r2.md#inputs-for-the-next-slice): resolve settings and policy before routing, re-read the cap under lock, claim before acquisition, record before heartbeat, verify before recording facts. Keep the 20 s exit budget shared. No end-to-end remote execution or release claim.
