# 032-479: ESLint fails before importing the config on Node 22.19.0

**Keep 434 red. Treat this as a shared JavaScript provider defect, not a
Rust regression or a failed remote install.** Do not discard observation
or count a different ESLint pin as a pass for this fixture.

[Candidate 5](../tasks/beta-7.md#candidate-5-installed-inputs), 2026-12-22:
`af03e530a81309ec097472d2398f80ad228f7e0d` (R5), Linux x64 workflow
`50940606851`. Stable: `squeal--v0.1.812` (`ace84ed8f3`). All experiments
below used a disposable Boat sandbox, isolated HOME, XDG and temp. No
managed tests, remote configuration, guest or live installation. Both
local CLI fixtures stopped with `stop --until-start`. Sandbox deleted.

## Controls (verified by experiment)

| Same ESLint 9.39.1 and A edit | Node 22.19.0 | Node 26.13.0 |
| --- | --- | --- |
| `node_modules/.bin/eslint lib/*.mjs` | Exit 1, expected finding | Exit 1, expected finding |
| R5 packaged `dist/cli/lint-worker.mjs` via the staged Rust `BRIDGE` | `inputs` error below | Two inputs, expected finding |
| Stable TypeScript `eslintProvider` and stable worker | Same `inputs` error | Two inputs, expected finding |
| R5 `bin/squeal run lint --wait 8000`, separate test-free copy | Exit 3, no verdict, zero states and results, same `lint.sqlite` meta error | Exit 1, one of two files, two states and results |

Expected: `no-unused-vars` at `lib/complex.mjs:1:32`, clean `lib/title.mjs`.
Observed error: `eslint.config.mjs does not load: Cannot convert undefined or null to object`.
Even `inputs` on `lib/title.mjs` alone reproduced it. In separate installs
with the **same config and lib bytes**, the direct CLI and unmodified R5
worker agreed on that finding on both Nodes for **9.39.5 and 10.13.0**.
Those are the pins in `test/lint/provider/provider.test.ts`, not the
retained lock. Their `lib/config/config-loader.js:234` and `:233` use
`delete require.cache?.[filePath]` respectively. No claim about the first
version to make this change.

- Verified `fixture434-r5.tar` SHA-256
  `008ceb3ec90b91c58eb3adbca6d54046aad8472bb13c765e89b7786598ecdd3b`.
  Used its README, 14 tracked files and supplied lock, not a re-resolution.
  Seeded with `pnpm install --ignore-scripts --frozen-lockfile`; pnpm
  12.30.1, fresh clone A and detached linked B installed offline frozen.
  Lock SHA-256 `b895a11f62039eda9a2226a3e05bcabb7e263fbb76b79af3ad07555f8877bcee`.
  Applied `A-edit` in order: independent test, complex, title. Changed
  Node on the same A install. B was not exercised. The native CLI controls
  copied manifest, lock, config and lib only, with ESLint-only `lib/**`
  policy, no tests and no remote. They were not session-start trials.
- `sha256sum` matched the checklist's archive, binary and runner host.
  Packaged lint worker SHA-256
  `399fb65df91bcc4282c819cbbe15741e4153956b1d6c5d062b3f11a38c0ce658`.
  Drove `open`, `refresh(fresh:false)`, `inputs`, then `lint` if keyed,
  over a private socket using `rust/crates/squeal-lint/src/provider/eslint/thread.rs:12-39`.
  For stable, replaced only the final CLI entry block in a disposable copy
  of `plugins/claude-code/dist/cli/squeal.mjs` with provider calls, using
  its intact sibling worker. That worker differs from R5 only in the
  `createRequire` preamble. `git diff squeal--v0.1.812 af03e530a8 -- src/core/lint`
  was empty. These controls compare providers, not stable daemon delivery.

## First failure and minimum reproduction

**Verified by experiment, R5, ESLint 9.39.1.** A separate diagnostic worker
logged the exception before first-line formatting. `open` declares the
correct config and tool. On 22 the first `refresh` already fails on
`squeal-config-probe.js`. The snapshot holds `package.json` and
`pnpm-lock.yaml`, not the config. `inputs` exposes the exception:

```text
TypeError: Cannot convert undefined or null to object
  loadConfigFile                  eslint/lib/config/config-loader.js:234:24
  ConfigLoader.calculateConfigArray                              :589:23
  #calculateConfigArray                                          :743:23
  ESLint.calculateConfigForFile   eslint/lib/eslint/eslint.js:1299:4
  Observer.loading -> EslintSession.computed (callers)
```

Line 234 executes `delete require.cache[filePath]` on an mtime change,
**before** the config import. A separate in-memory loader trace measured
`typeof require.cache` there: `undefined` on 22, `object` on 26.
The traced workers had empty `execArgv`, `TSESTREE_SINGLE_RUN=false`, no
initial `NODE_PATH`, then the project's three pnpm paths. Both resolved the
project's pnpm `eslint/lib/api.js` and its own
`lib/config/config-loader.js` as CommonJS. No bundled ESLint substitution.

**Verified by experiment, both Nodes.** No Squeal, worker, pnpm or ESLint
needed. Run in fresh processes:

```js
// cache.cjs
console.log(typeof require.cache);
delete require.cache[__filename];
```

```js
// probe.mjs, beside cache.cjs
import { registerHooks } from 'node:module';
registerHooks({ load: (url, context, next) => next(url, context) });
await import('./cache.cjs');
```

Equivalent harness result: 22 prints `undefined` and throws; 26 prints `object` and
completes. No hooks, resolve only, or project `createRequire` instead of
`import()` completed on both. The same matrix with the real project API,
`loadESLint({cwd})` and `calculateConfigForFile` isolated the same pair:
load hook plus dynamic import, not the FS wrappers or pnpm shim.

**Read in source code.** Node's embedded `internal/modules/esm/translators`
(22.19.0:122-167,258-277) uses a special `require` without `cache` for
non-null CJS source. 26.13.0:246-252 routes synchronously loaded source
through the module loader. In R5 `src/core/lint/provider/worker.ts` installs
`observe.ts:56-75` before `session.ts:135-150` resolves from the real project
root, prepends pnpm shim paths and dynamically imports that API.
`session.ts:187-193,371-396` catches
probe failure and labels the later failure. This is not the deliberate
`Unobserved` refusal.

**Read in source code, R5.** Under `rust/crates/`, `squeal-cli/src/daemon/settings.rs`
selects the caller's first executable Node on absolute PATH entries.
`squeal-daemon/src/registration/{mod.rs,analysis/lint.rs}` passes the local
worktree's `session_node`, environment, root and sibling worker to the
bridge. No remote runner handshake selects that Node. [439](../tasks/beta-7.md#439-a-verdict-for-the-default-lint-group)
concerns an absent second tool. Here only ESLint was selected and present.
[471](../tasks/beta-7.md#471-keep-the-remote-pnpm-selection) concerns remote
bootstrap, not local config loading.

**Inferred:** this reproduces 434's
stored diagnostic, but the original run retained neither a stack nor the
provider process environment. Its precise process identity is not proven.

## Checks and identity decision

**Verified by experiment, diagnostic copies only.** Entering the same 9.39.1
API via the project's `require` with observation intact yielded the expected
finding on both Nodes. In a separate importing config, both the config and
`rules.mjs` had held hashes matching disk. Changing the import's rule and
requesting thread refresh cleared the finding. Editing the root config and
requesting instance refresh produced `no-undef`. Both changed the key.
Forcing `Observer.saw` false returned `off` on both. This tests explicit
refresh levels, not automatic invalidation or a proposed repair.

**Verified by experiment, identity counterexample.** On 22.19.0 with 9.39.5,
an inline rule reported only if `createRequire(import.meta.url)`'s
`require.cache[require.resolve('eslint')]` had children. The R5 worker
reported clean, the alternate entry reported one finding. Same bytes,
closure and v6 `createLintKeyer` key `417fae49e05c…` using the stable
bundled keyer and a fixed `same-install` fingerprint. On 26 both reported
one. This is synthetic evidence of changed semantics, not an observed
published plugin or a stored stale result.

**Inferred recommendation, R5.** A general entry change needs a distinct
provider identity, not silent reuse of v6. See [017 D5](../../017-lint-checks/spec.md#d5-keys),
[0.1.392 B1](../../017-lint-checks/reviews/0.1.392.md), `src/core/lint/{provider/protocol.ts,pass/keys.ts}`
and the exact Rust version check in `rust/crates/squeal-lint/src/provider/eslint/{mod,protocol}.rs`.
A no-result-only exception would need proof it cannot reinterpret an old
successful key. A fixture-only pin change needs no new identity but does
not fix 9.39.1. Seek approval before changing frozen lint inputs or
accepting different keys or outcomes from stable ([032 D3 and D15](../spec.md)).
Keep old vectors and exercise the new identity in both implementations:
`test/contracts/keys/lint-vectors.ts:44` hardcodes 6, so a constant change
alone need not trip drift. Regenerate affected contracts together. Changing
a value in the existing field does not itself require changing the key
encoding, global `KEY_FORMAT_VERSION` or runner-host wire shape.

Add a shared regression with exact 9.39.1 on both Nodes, direct CLI versus
packaged provider, then fail, clean and recovery through the native lint
command. Assert config and import hashes, automatic re-key after an import
edit, refusal of unseen loads, and no reuse of incompatible old results.
Keep both newer controls. No managed rerun or release exception follows
from these probes.
