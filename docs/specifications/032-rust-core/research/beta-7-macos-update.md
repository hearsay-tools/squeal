# 032-478: two removed-root failures on macOS

Keep the gate closed. Supply the restored TypeScript watcher and capture
native refusal separately before attributing either failure to the updater.

All tags below refer to [candidate 5](https://github.com/hearsay-tools/squeal/tree/af03e530a81309ec097472d2398f80ad228f7e0d),
`af03e530a81309ec097472d2398f80ad228f7e0d` (0.2.0-beta.7).
CI observations are from the supplied [macOS 26 arm64 job](https://github.com/hearsay-tools/squeal/actions/runs/50940606657/job/157255455927),
lines 1457–1463 and 1576–1599, not a rerun. Rust paths below are under
`rust/crates/squeal-cli/` unless noted.

| Question | Finding |
| --- | --- |
| Which wait failed? | **Verified by experiment (CI).** The restored TypeScript launcher in `main tree` returned 3 after 1,298 ms. Its daemon recorded a failed `@parcel/watcher` import. |
| What did the inventory test prove? | **Verified by experiment (CI).** Native rollback listed the removed sibling and reached confirmation. The Python wrapper returned 1 but did not show the refusal reason. The later retention assertions never ran. |
| Same defect? | **Inferred.** No common cause established. One test never requests a TypeScript restart. Losing the final PTY read alone reproduces its exact assertion failure on Linux. |

## Which installation and which root?

**Read in source code.** In `tests/update/`, see `mod.rs:11–35,66–85`,
`fixture.rs` and `removed.rs:22–101,121–152`.
`temp()` canonicalizes `/tmp` before creating a private home, not under
an inherited `TMPDIR`. The fixture clears the environment except PATH and
sets its own temp, XDG, installation and runner paths. The checkout CLI
bundle is both the runner host and the backup shell launcher's Node target.
The locally installed archive contains a version-reporting stub. The native
starts and rollback use Cargo's real `CARGO_BIN_EXE_squeal`, not that stub.
The project contains a node:test config and `a.test.mjs`, no dependency
install or explicit baseline. Main and two detached siblings register in
one clone before Git removes one sibling. Its registration survives.

**Verified by experiment (CI), read in source code.** The inventory failure
finished first, the unreadable-store refusal passed, then the retirement
case failed. These are separate temporary homes, not successive operations
on one daemon. In `tests/update/removed.rs:154–229`, the last case already checked the
removed label, reused the old path for an unrelated clone, ran native
`update --rollback --yes`, verified unchanged replacement files, no listed
PID and absent or empty store/code/lint WALs. The restored launcher's version
matched the checkout, not the generic 0.1.x target caption. Its `start`
returned success. `status --json --wait 30000 a.test.mjs` then failed at
`tests/update/mod.rs:68`. Revision 0, listed but unknown, `no-daemon`, and the startup
error in `daemonNotes` distinguish this from a deadline or test failure.
The panic precedes explicit TypeScript stop and `selection.result == pass`.

## Watcher prerequisite, not a broader test matrix

**Read in source code.** `.github/workflows/rust.yml` installs no JS dependencies.
`src/harness/build.ts:210–212` leaves Parcel external. The committed
`plugins/claude-code/dist/cli/squeal.mjs:89984–89992,90116–90132` selects
Parcel on Darwin, tries its own import then project resolution and rethrows
the original error if resolution fails. Linux defaults to a directory
watcher. See `src/core/watcher/{backend,parcel-backend}.ts`.

**Verified by experiment (Linux Boat).** With pnpm 12.15.0 in a separate
copy of the exact root manifest, lock, workspace file and lint toolchain
manifest, `pnpm --filter squeal install --prod --frozen-lockfile --ignore-scripts`
installed 16 packages including `@parcel/watcher` 2.6.0, unchanged lock,
no tsx or toolchain install. Linking only that watcher directory into
`plugins/claude-code/node_modules/@parcel/watcher` changed a bundle-directory
ESM import from `ERR_MODULE_NOT_FOUND` to successful subscribe/unsubscribe
on both Nodes. Checkout root `node_modules` stayed absent.

**Read in source code.** A full install supplies `node_modules/.bin/tsx`.
`has_packer()` (`tests/update/mod.rs:143–147`)
then activates 18 otherwise early-returning update bodies: 14 `stopped`
scenarios, two `harness` and two `live`. It also changes `pack()` and
`live::start_writers` checks. `tests/update/live.rs:266–290` copies `dist` outside
checkout resolution. Outside update, `tests/{checks,ci,code_gate}/mod.rs`
select additional TS comparisons or Vitest work. This is not equivalent to
supplying one missing binding.

## Was the native switch refused for the right reason?

**Read in source code.** `tests/update/removed.rs:233–301` makes `third` before the
prompt but starts it only after seeing `[y/N]`. Darwin uses `ps -axww`
(`squeal-ps/src/darwin.rs`), not Linux `/proc`. `src/update/active.rs`
rejoins spaced paths, checks PID and Stats, and resolves missing Git IDs
through `active/recorded.rs`. The first list in CI was correct: one PID, common
dir plus main, live and removed. `spawned` can mean a new registration on
the same daemon after a fenced Status, not a second PID or completed listing
(`src/lifecycle/native.rs:324–355`). `src/update/stop.rs:28–32` rediscovers
and compares before shutdown. Discovery itself can fail. Every execution
error returns 1 and attempts to write stderr (`src/update/mod.rs:19–30`).

**Verified by experiment (Linux Boat).** Python 3.12.3, both Nodes, external
PATH probes only. The Python parent closes its slave, reads the prompt
(60 s bound), writes `y` after `start`, waits for exit (90 s), then drains
the master (5 s). Only the post-wait read contained both the echo and
exact refusal. Recording that read
but returning EOF instead reproduced the prompt-only panic at line 294 on
both runs despite genuine refusal. A separate driver kept PTY stdin, read
the prompt from a stderr pipe, started `third` via a symlink to `/tmp`, then
answered and drained the pipe. Real and aliased cwd checks agreed. Four
lines became five and stayed five on the same PID, including both `third`
and the removed label. Exit 1, `daemon inventory changed; check again`,
launcher bytes and `native/current` target all checked out.

**Inferred, open on Darwin.** Tail loss fits the missing echo and diagnostic;
CI cannot prove it. Line 293 checks the wrapper, not the child independently.
Line 294 omits wrapper stderr, so even a Python exception can look similar.
Keep the prompt barrier and bounds. Keep stdin on the terminal as in
`tests/update/channel.rs:28–50`. Read stderr separately through the prompt
and EOF. Report wrapper errors and child status separately. Require the
exact refusal and unchanged state before teardown. Retain the unnamed-root
refusal and real post-switch pass. Require working Node, Python PTY and a
real Darwin watcher import from the bundle directory: all three tests can
return early when Node cannot spawn. No skip, longer wait or updater change.

**Verified by experiment (controls).** Isolated Linux x64 Boat, Rust 1.100.1,
debug info off, Node 22.19.0 and 26.13.0. From `rust/`:

```sh
cargo test --locked -p squeal-cli --features squeal-daemon/dev-harness \
  --test cli -- update::removed:: --test-threads=1
```

Passed 3/3 per Node before and after the link. Linux did
not exercise FSEvents or Darwin PTY closure. Both fixture source hashes and
the CLI bundle matched the staged commit after probing. Sandbox deleted.
