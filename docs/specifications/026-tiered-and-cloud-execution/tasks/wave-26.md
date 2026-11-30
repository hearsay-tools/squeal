# Spec 026 Wave 26: the local listing of a dormant worktree and the `remote-key` default (rows `026-64` to `026-68`)

Approved by the human on 2026-11-30 (session `1f47b4e0`). The contract is spec 026 Part 5 (D25 to D29). W1 and W2 start while wave 25 is in review; W3 to W5 are briefed here once row 026-63 reports its numbers.

Rules for every worker: do not edit `docs/`. Do not run `pnpm run build` or commit `plugins/*/dist`. No key-format change (`test/keys/key-format.test.ts` stays green without a raise). No test reads the real home directory, real `~/.ssh` or `~/.config/squeal/remote.json`, and none reaches a real remote machine. A direct `vitest` run gets explicit paths and a timeout (`timeout 600 pnpm exec vitest run <paths>`). Finish with lint, typecheck and one read of `squeal status <changed paths>`; report what is still pending as pending, do not wait for a whole affected set. List the decisions the spec did not settle and every exported name you added or changed.

## W1: row `026-64`. Shape: **slice**. Use /worker.

**Outcome.** A legacy `remote.json` entry and a stack with no `local` pool key to the remote machine by default, and an entry can turn the dormant listing off.

**Read.** Spec 026 D10, D18.2, D18.3, D25.

**Seam.** `src/core/runner-host/remote/settings.ts`: `LANE_DEFAULTS.environmentMode` (about line 104), applied in `tiersOf` (about 365), and `ENTRY_KEYS` (about 235). `src/core/runner-host/remote/pools.ts`: `STACK_KEYS` (about 133), `stackOf`, `mixedEnvironments` (about 188), `stackFor` (about 211). First edit: a failing test in `test/runner-host/remote/` that a legacy entry with no `environmentMode` reads `"remote-key"`. A pool is shared by stacks, so a pool that sets none keeps "not set" until `stackFor` fills the stack's default (`"match-local"` beside a `local` pool, `"remote-key"` otherwise); `mixedEnvironments` judges explicit values against that default. Then `listWhenDormant`: a boolean in `ENTRY_KEYS` and `STACK_KEYS`, refused on a pool, carried on `RemoteLane` and `RemoteStack` (default `true`).

**Owns:** `settings.ts`, `pools.ts`, their tests, the tests elsewhere that relied on the implicit `"match-local"` (give them the explicit value when that is what they test; do not weaken an assertion), and the four copies of `plugins/*/skills/squeal/references/policy.md`. Nothing reads `listWhenDormant` yet: row 026-68 wires it. Leave `lane.ts`, `daemon-lane.ts`, `remote-key.ts` and the store to W2.

**Done when** tests show: each default of D25.1 (legacy, remote-only stack, stack with `local`, an explicit value on each); the D18.3 problems still raised, with a pool that sets no mode accepted in both kinds of stack; `listWhenDormant` parsed on both entry shapes, a non-boolean and the key on a pool reported as problems; the remote and end-to-end tests of `test/runner-host/remote/`, `test/e2e/spec-026-*` and `test/daemon/*lane*` pass on Node 26 and on the 22.19 floor; the reference documents both keys and D25.3's note for an older Squeal.

## W2: row `026-65`. Shape: **slice**. Use /worker.

**Outcome.** After one connect under `"remote-key"`, every worktree of the clone can read which machine that lane or pool last verified, with no connect.

**Read.** Spec 026 D10, D26, D29.3; `src/core/runner-host/remote/remote-key.ts`.

**Seam.** `src/core/runner-host/remote/lane.ts` sets `remoteCore` in `compared` (about line 635) when the check passes under `"remote-key"`. First edit: a failing test that this moment reports the remote's `{ nodeVersion, platform, arch }` through a new lane option (a callback, as `onRecovered` is), which `daemon-lane.ts` passes up and the daemon writes to the store. The record: one shared `meta` row of the clone's store (outside `WORKTREE_META_ROWS`), keyed by the pool's name or the legacy entry's key and a hash of the lane's `provider`, `target`, `node` and `providerConfig`; it holds the triple and the time. Put the write, the read and the key in one small module (for example `src/core/runner-host/remote/machine-record.ts`): `recordVerifiedMachine(...)`, `verifiedMachine(store, stack)` answering the first pool in stack order that has a record, or `null`.

**Owns:** the new module and its tests, the callback in `lane.ts` and `daemon-lane.ts`, the one wiring line in `src/core/daemon/daemon.ts` where `createDaemonRemote` is called, and a helper that formats the triple for status (`linux/x64, Node v26.13.0`). Do not change the status lines themselves, `settings.ts` or `pools.ts` (W1), or the scheduler. Row 026-68 reads the record.

**Done when** tests show: a passing connect under `"remote-key"` writes the record and a second worktree's store handle on the same clone reads it; nothing is written under `"match-local"` or when the check fails; a changed `target`, `node`, `providerConfig` or provider reads `null`; a stack reads its first pool with a record; a newer connect replaces the triple.
